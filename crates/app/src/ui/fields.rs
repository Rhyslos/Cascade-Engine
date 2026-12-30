//! The shared fields every panel uses, remade from the earlier engine's
//! kit: the text box, the number box (typed, or dragged across), the
//! dropdown (with a box to find a choice in once the list is longer than
//! a handful), the checkbox, the icon button, renaming a row in place,
//! and the card and row that hold them in Properties.
//!
//! A field is a dark box 24 tall whose border turns to the accent while
//! the keyboard is in it. The editing inside is egui's own (its text box,
//! its number that can be dragged), drawn without egui's own frame.

use super::icons::{self, Icon};
use super::theme::{colour, size, text};
use super::widgets::{width_of, words, words_cut};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Id, Key, Layout, Margin, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};

/// A list longer than this opens with a box to find a choice in.
pub(crate) const HANDFUL: usize = 6;

/// An axis, for the small coloured letter before a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    /// Across: red.
    X,
    /// Up: green.
    Y,
    /// A width: red, as X.
    W,
    /// Forward: blue.
    Z,
    /// A height: green, as Y.
    H,
    /// A depth: blue, as Z.
    D,
}

impl Axis {
    pub(crate) fn letter(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::W => "W",
            Self::H => "H",
            Self::Z => "Z",
            Self::D => "D",
        }
    }

    fn colour(self) -> Color32 {
        match self {
            Self::X | Self::W => colour::AXIS_X_TEXT,
            Self::Y | Self::H => colour::AXIS_Y_TEXT,
            Self::Z | Self::D => colour::AXIS_Z_TEXT,
        }
    }
}

/// A field's box over `rect`: its fill, and its border, in the accent
/// while `lit`.
fn paint_box(ui: &Ui, rect: Rect, lit: bool) {
    let edge = if lit {
        colour::ACCENT
    } else {
        colour::FIELD_BORDER
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(size::radius::CONTROL),
        colour::FIELD,
        Stroke::new(size::LINE, edge),
        StrokeKind::Inside,
    );
}

/// A field `width` wide (the room left if not finite) round what `inside`
/// draws, which says whether the box is lit. The box is painted under its
/// contents, after them, as its border depends on them.
fn boxed<R>(ui: &mut Ui, width: f32, inside: impl FnOnce(&mut Ui) -> (R, bool)) -> (Rect, R) {
    let width = if width.is_finite() {
        width
    } else {
        ui.available_width()
    };
    let (rect, _) = ui.allocate_exact_size(vec2(width.max(0.0), size::FIELD_H), Sense::hover());
    let under = ui.painter().add(egui::Shape::Noop);
    let room = rect.shrink2(vec2(size::FIELD_PAD, 0.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(room)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = size::GAP;
    plain_editing(&mut child);
    let (answer, lit) = inside(&mut child);
    let edge = if lit {
        colour::ACCENT
    } else {
        colour::FIELD_BORDER
    };
    ui.painter().set(
        under,
        egui::epaint::RectShape::new(
            rect,
            CornerRadius::same(size::radius::CONTROL),
            colour::FIELD,
            Stroke::new(size::LINE, edge),
            StrokeKind::Inside,
        ),
    );
    (rect, answer)
}

/// egui's own editing, without its own frame or fills, in the field's
/// words.
pub(super) fn plain_editing(ui: &mut Ui) {
    let visuals = ui.visuals_mut();
    visuals.selection.stroke = Stroke::new(size::LINE, colour::TEXT_EMPHASIS);
    visuals.selection.bg_fill = super::theme::mix(colour::ACCENT, colour::FIELD, 0.4);
    visuals.extreme_bg_color = Color32::TRANSPARENT;
    visuals.override_text_color = Some(colour::TEXT_PRIMARY);
    for state in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.noninteractive,
    ] {
        state.bg_stroke = Stroke::NONE;
        state.bg_fill = Color32::TRANSPARENT;
        state.weak_bg_fill = Color32::TRANSPARENT;
        state.fg_stroke = Stroke::new(size::LINE, colour::TEXT_PRIMARY);
    }
    ui.style_mut().override_font_id = Some(text::row());
}

/// Says what a field holds, for screen readers and tests.
pub(super) fn named(response: &Response, kind: WidgetType, name: &str, value: &str) {
    #[cfg(test)]
    super::test_window::note(response, name);
    let enabled = response.enabled();
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(kind, enabled, name);
        info.current_text_value = Some(value.to_string());
        info
    });
}

/// A box for words, `width` wide (`f32::INFINITY` for the room left),
/// showing `hint` quietly while empty. `name` is what it holds.
pub(crate) fn text_box(
    ui: &mut Ui,
    name: &str,
    value: &mut String,
    hint: &str,
    width: f32,
) -> Response {
    let (_, response) = boxed(ui, width, |ui| {
        let response = bare_line(ui, name, value, hint, text::row());
        let lit = response.has_focus();
        (response, lit)
    });
    response
}

/// A box for a password, the width left: dots, whatever's typed. `name` is
/// what it holds.
pub(crate) fn password_box(ui: &mut Ui, name: &str, value: &mut String) -> Response {
    let (_, response) = boxed(ui, f32::INFINITY, |ui| {
        let response = ui.add(
            egui::TextEdit::singleline(value)
                .password(true)
                .frame(Frame::NONE)
                .margin(Margin::ZERO)
                .font(text::row())
                .text_color(colour::TEXT_PRIMARY)
                .desired_width(f32::INFINITY),
        );
        named(&response, WidgetType::TextEdit, name, "");
        let lit = response.has_focus();
        (response, lit)
    });
    response
}

/// A box for several lines of words, the width left, `rows` lines high at
/// least and growing with what's typed, showing `hint` quietly while
/// empty: a line's words in a conversation. `name` is what it holds.
pub(crate) fn text_area(
    ui: &mut Ui,
    name: &str,
    value: &mut String,
    hint: &str,
    rows: usize,
) -> Response {
    let mut lit = false;
    let inner = Frame::new()
        .fill(colour::FIELD)
        .corner_radius(CornerRadius::same(size::radius::CONTROL))
        .inner_margin(Margin::symmetric(size::FIELD_PAD as i8, 4))
        .show(ui, |ui| {
            plain_editing(ui);
            let response = ui.add(
                egui::TextEdit::multiline(value)
                    .frame(Frame::NONE)
                    .margin(Margin::ZERO)
                    .font(text::row())
                    .text_color(colour::TEXT_PRIMARY)
                    .hint_text(RichText::new(hint).color(colour::TEXT_META))
                    .desired_rows(rows)
                    .desired_width(f32::INFINITY),
            );
            lit = response.has_focus();
            response
        });
    let edge = if lit {
        colour::ACCENT
    } else {
        colour::FIELD_BORDER
    };
    ui.painter().rect_stroke(
        inner.response.rect,
        CornerRadius::same(size::radius::CONTROL),
        Stroke::new(size::LINE, edge),
        StrokeKind::Inside,
    );
    named(&inner.inner, WidgetType::TextEdit, name, value);
    inner.inner
}

/// A line to type on with no box around it, filling the width left,
/// showing `hint` quietly while empty. `name` is what it's for.
pub(crate) fn bare_line(
    ui: &mut Ui,
    name: &str,
    value: &mut String,
    hint: &str,
    font: egui::FontId,
) -> Response {
    let response = ui.add(
        egui::TextEdit::singleline(value)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .font(font)
            .text_color(colour::TEXT_PRIMARY)
            .hint_text(RichText::new(hint).color(colour::TEXT_META))
            .desired_width(f32::INFINITY),
    );
    named(&response, WidgetType::TextEdit, name, value);
    response
}

/// Puts the keyboard on the field `field` (a box for words) with all of
/// its `value` chosen, so typing replaces it: for a name just made.
pub(crate) fn choose_all(ui: &Ui, field: &Response, value: &str) {
    field.request_focus();
    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), field.id).unwrap_or_default();
    let all = egui::text::CCursorRange::two(
        egui::text::CCursor::new(0),
        egui::text::CCursor::new(value.chars().count()),
    );
    state.cursor.set_char_range(Some(all));
    state.store(ui.ctx(), field.id);
}

/// Gives `field` the keys with its cursor after the last of `value`.
pub(crate) fn cursor_at_end(ui: &Ui, field: &Response, value: &str) {
    field.request_focus();
    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), field.id).unwrap_or_default();
    let end = egui::text::CCursor::new(value.chars().count());
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(end)));
    state.store(ui.ctx(), field.id);
}

/// A search box: a magnifying glass, then a box for words, `width` wide,
/// showing `hint` quietly while empty. `name` is what it searches.
pub(crate) fn search_box(
    ui: &mut Ui,
    name: &str,
    value: &mut String,
    hint: &str,
    width: f32,
) -> Response {
    let (_, response) = boxed(ui, width, |ui| {
        let (spot, _) =
            ui.allocate_exact_size(vec2(size::ICON_SMALL, size::ICON_SMALL), Sense::hover());
        super::icons::icon(ui.painter(), spot, Icon::Search, colour::TEXT_META);
        let response = bare_line(ui, name, value, hint, text::row());
        let lit = response.has_focus();
        (response, lit)
    });
    response
}

/// How a number box reads and changes its number.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Number {
    /// The small coloured letter before it, if it's along an axis.
    pub(crate) axis: Option<Axis>,
    /// How much it changes for each point dragged across.
    pub(crate) speed: f64,
    /// The least and most it may be.
    pub(crate) range: std::ops::RangeInclusive<f64>,
    /// How many places after the point it shows.
    pub(crate) decimals: usize,
    /// Words after the number: a unit.
    pub(crate) unit: &'static str,
    /// Whether it stands for several things whose numbers differ: it shows
    /// a dash until it's typed in or dragged.
    pub(crate) mixed: bool,
}

impl Default for Number {
    fn default() -> Self {
        Self {
            axis: None,
            speed: 0.05,
            range: f64::MIN..=f64::MAX,
            decimals: 2,
            unit: "",
            mixed: false,
        }
    }
}

impl Number {
    /// A whole number from `least` to `most`, a step every few points.
    pub(crate) fn whole(least: f64, most: f64) -> Self {
        Self {
            speed: 0.25,
            range: least..=most,
            decimals: 0,
            ..Self::default()
        }
    }

    /// Along `axis`.
    pub(crate) fn on(mut self, axis: Axis) -> Self {
        self.axis = Some(axis);
        self
    }

    /// With `unit` after it.
    pub(crate) fn unit(mut self, unit: &'static str) -> Self {
        self.unit = unit;
        self
    }

    /// Standing for several things whose numbers differ, if `mixed`.
    pub(crate) fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }
}

/// What a box shows for several things whose values differ.
pub(crate) const MIXED: &str = "—";

/// A box for a number, `width` wide: typed after a click, or dragged
/// across to change it. Kept in `number.range`; a typed word that isn't a
/// number leaves the value as it was. `name` is what it holds.
pub(crate) fn number_box<N: egui::emath::Numeric>(
    ui: &mut Ui,
    name: &str,
    value: &mut N,
    number: &Number,
    width: f32,
) -> Response {
    let (_, response) = boxed(ui, width, |ui| {
        if let Some(axis) = number.axis {
            super::widgets::label(ui, axis.letter(), text::row(), axis.colour());
        }
        let (unit, whole) = fitted(ui, value.to_f64(), number);
        let decimals = number.decimals;
        let mut drag = egui::DragValue::new(value)
            .speed(number.speed)
            .range(number.range.clone())
            .max_decimals(number.decimals)
            .min_decimals(number.decimals)
            .custom_parser(read_number);
        drag = if number.mixed {
            drag.custom_formatter(|_, _| MIXED.to_string())
        } else {
            drag.suffix(unit)
        };
        if whole.is_some() && !number.mixed {
            drag = drag.custom_formatter(move |value, _| shortened(value, decimals));
        }
        // The number sits at the left, as the design draws it; the room
        // after it drags the number too, so the whole box can be dragged.
        // Typing after a click in the room selects the number first, as a
        // click on the number itself does, so what's typed replaces it.
        ui.style_mut().override_font_id = Some(text::mono());
        // No least width: egui would centre a short number ("60") in it,
        // out of line with longer ones ("16 px") above and below.
        ui.spacing_mut().interact_size.x = 0.0;
        let drag_id = ui.next_auto_id();
        let select_id = drag_id.with("select all");
        if ui.data_mut(|d| d.remove_temp::<bool>(select_id)).is_some() {
            let mut state =
                egui::text_edit::TextEditState::load(ui.ctx(), drag_id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(usize::MAX),
                )));
            state.store(ui.ctx(), drag_id);
        }
        let mut response = ui.add(drag);
        let rest = ui.available_rect_before_wrap();
        if rest.width() > 0.0 {
            let room = ui
                .interact(rest, response.id.with("rest"), Sense::CLICK | Sense::DRAG)
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            if room.clicked() {
                // A click anywhere in the box types into it, as a click
                // on the number does.
                ui.memory_mut(|m| m.request_focus(response.id));
                ui.data_mut(|d| d.insert_temp(select_id, true));
            }
            if room.dragged() && !response.has_focus() {
                // Small moves add up until they make a whole step, so a slow
                // drag still changes a whole number.
                let carry_id = response.id.with("carry");
                let mut carry = if room.drag_started() {
                    0.0
                } else {
                    ui.data(|d| d.get_temp::<f64>(carry_id)).unwrap_or(0.0)
                };
                carry += f64::from(room.drag_delta().x) * number.speed;
                let step = 10f64.powi(-i32::try_from(number.decimals).unwrap_or(0));
                let whole_steps = (carry / step).trunc() * step;
                if whole_steps != 0.0 {
                    let was = value.to_f64();
                    let moved =
                        (was + whole_steps).clamp(*number.range.start(), *number.range.end());
                    carry -= whole_steps;
                    if moved != was {
                        *value = N::from_f64(moved);
                        response.mark_changed();
                    }
                }
                ui.data_mut(|d| d.insert_temp(carry_id, carry));
            }
            response = response.union(room);
        }
        if let Some(whole) = whole.filter(|_| !number.mixed) {
            response = response.on_hover_text(whole);
        }
        named(
            &response,
            WidgetType::DragValue,
            name,
            &value.to_f64().to_string(),
        );
        let lit = response.has_focus() || response.dragged();
        (response, lit)
    });
    response
}

/// `value` with no more decimals than it needs, `most` at most.
fn shortened(value: f64, most: usize) -> String {
    egui::emath::format_with_decimals_in_range(value, 0..=most)
}

/// The unit after `value`, if there's room for it in `ui`: and all of it in
/// words, if that's too long.
fn fitted(ui: &Ui, value: f64, number: &Number) -> (&'static str, Option<String>) {
    let long = |words: &str| super::widgets::width_of(ui, words, text::mono());
    // It may go nearly up to the box's side.
    let room = ui.available_width() + size::FIELD_PAD - 2.0 * size::LINE;
    let whole = format!("{value:.*}{}", number.decimals, number.unit);
    if long(&whole) <= room {
        return (number.unit, None);
    }
    let short = shortened(value, number.decimals);
    let unit = match long(&format!("{short}{}", number.unit)) <= room {
        true => number.unit,
        false => "",
    };
    (unit, Some(whole))
}

/// A typed number, read leniently: spaces anywhere and a comma for the
/// point are fine, as is a unit after it ("16 px"). Nothing that isn't a
/// finite number.
pub(crate) fn read_number(typed: &str) -> Option<f64> {
    let cleaned: String = typed
        .trim()
        .trim_end_matches(|c: char| c.is_alphabetic() || c == '°' || c == '%' || c == '×')
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    if cleaned.is_empty() || cleaned.len() > 64 {
        return None;
    }
    cleaned.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// Whether a choice's name matches what was typed to find it: every word
/// typed is in it, ignoring case.
pub(crate) fn matches(name: &str, typed: &str) -> bool {
    let name = name.to_lowercase();
    typed
        .split_whitespace()
        .all(|word| name.contains(&word.to_lowercase()))
}

/// A dropdown `width` wide showing `choices[*chosen]`: a click opens the
/// list under it, and picking a row changes `chosen`. A list longer than
/// [`HANDFUL`] opens with a box to find a choice in, Enter there taking
/// the first choice found. Whether a new choice was made.
pub(crate) fn dropdown(
    ui: &mut Ui,
    name: &str,
    chosen: &mut usize,
    choices: &[&str],
    width: f32,
) -> bool {
    dropdown_of(ui, name, chosen, choices, None, width)
}

/// A dropdown of pictures, as [`dropdown`]: each row with its picture,
/// `pictures[n]` for `choices[n]` (none for a choice with nothing to see,
/// such as No picture).
pub(crate) fn picture_dropdown(
    ui: &mut Ui,
    name: &str,
    chosen: &mut usize,
    choices: &[&str],
    pictures: &[Thumb],
    width: f32,
) -> bool {
    dropdown_of(ui, name, chosen, choices, Some(pictures), width)
}

/// A picture to show small: its texture, and its size in pixels.
pub(crate) type Thumb = Option<(egui::TextureId, [u32; 2])>;

/// A dropdown's box alone, `width` wide and showing `shown`, for a list of
/// the caller's own: its popup's ID is the box's with `list`.
pub(crate) fn dropdown_box(ui: &mut Ui, name: &str, shown: &str, width: f32) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(width.max(0.0), size::FIELD_H), Sense::click());
    named(&response, WidgetType::ComboBox, name, shown);
    let open = egui::Popup::is_id_open(ui.ctx(), response.id.with("list"));
    if ui.is_rect_visible(rect) {
        paint_box(ui, rect, open || response.has_focus());
        let room = rect.shrink2(vec2(size::FIELD_PAD, 0.0));
        let ink = if ui.is_enabled() {
            colour::TEXT_PRIMARY
        } else {
            colour::TEXT_FAINT
        };
        words(ui, room, Align2::LEFT_CENTER, shown, text::row(), ink);
        let arrow = Rect::from_center_size(
            pos2(room.right() - size::ICON_SMALL / 2.0 + 2.0, room.center().y),
            vec2(size::ICON_SMALL, size::ICON_SMALL),
        );
        icons::icon(ui.painter(), arrow, Icon::ChevronDown, colour::TEXT_META);
    }
    response
}

fn dropdown_of(
    ui: &mut Ui,
    name: &str,
    chosen: &mut usize,
    choices: &[&str],
    pictures: Option<&[Thumb]>,
    width: f32,
) -> bool {
    let shown = choices.get(*chosen).copied().unwrap_or("");
    let width = if width.is_finite() {
        width
    } else {
        ui.available_width()
    };
    let response = dropdown_box(ui, name, shown, width);
    let popup_id = response.id.with("list");
    let before = *chosen;
    egui::Popup::menu(&response)
        .id(popup_id)
        .width(width)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_min_width(width - 2.0 * size::MENU_PAD);
            let find_id = popup_id.with("find");
            let mut typed: String = ui.data(|d| d.get_temp(find_id)).unwrap_or_default();
            // Enter in the find box takes the first choice it finds.
            let mut take_first = false;
            if choices.len() > HANDFUL {
                let first =
                    !ui.data(|d| d.get_temp::<bool>(find_id.with("shown")).unwrap_or(false));
                let found = text_box(ui, "Find", &mut typed, "Find…", f32::INFINITY);
                if first {
                    found.request_focus();
                    ui.data_mut(|d| d.insert_temp(find_id.with("shown"), true));
                }
                take_first = found.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                ui.add_space(size::MENU_PAD);
                ui.data_mut(|d| d.insert_temp(find_id, typed.clone()));
            }
            if take_first && let Some(first) = choices.iter().position(|c| matches(c, &typed)) {
                *chosen = first;
                ui.close();
                return;
            }
            let mut any = false;
            super::widgets::popup_list(size::MENU_ROW_H * 12.0).show(ui, |ui| {
                for (index, choice) in choices.iter().enumerate() {
                    if !matches(choice, &typed) {
                        continue;
                    }
                    any = true;
                    let after = if index == *chosen { "✓" } else { "" };
                    let row = match pictures {
                        Some(pictures) => super::widgets::menu_row_picture(
                            ui,
                            pictures.get(index).copied().flatten(),
                            choice,
                            after,
                        ),
                        None => super::widgets::menu_row(ui, choice, after),
                    };
                    if row.clicked() {
                        *chosen = index;
                        ui.close();
                    }
                }
                if !any {
                    super::widgets::label(ui, "Nothing matches", text::row(), colour::TEXT_META);
                }
            });
        });
    if !egui::Popup::is_id_open(ui.ctx(), popup_id) {
        ui.data_mut(|d| {
            d.remove::<String>(popup_id.with("find"));
            d.remove::<bool>(popup_id.with("find").with("shown"));
        });
    }
    *chosen != before
}

/// A checkbox: a small rounded square, filled with the accent and ticked
/// while on. `name` is what it sets. Whether it was changed.
pub(crate) fn checkbox(ui: &mut Ui, name: &str, on: &mut bool) -> Response {
    checkbox_of(ui, name, on, false)
}

/// A line of a card that's a checkbox and its `words`, with no label before them.
pub(crate) fn checkbox_line(ui: &mut Ui, words: &str, on: &mut bool) {
    ui.horizontal(|ui| checkbox_words(ui, words, words, on));
}

/// A checkbox with its `words` after it, either of them ticking it: the
/// words are as much the box as the box is.
pub(crate) fn checkbox_words(ui: &mut Ui, name: &str, words: &str, on: &mut bool) -> Response {
    let mut response = checkbox(ui, name, on);
    let label = ui.add(
        egui::Label::new(
            RichText::new(words)
                .font(text::row())
                .color(colour::TEXT_LABEL),
        )
        .selectable(false)
        .sense(Sense::click()),
    );
    if label.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response | label
}

/// A checkbox standing for several things, some ticked and some not if
/// `mixed`: it shows a dash, and a click ticks them all.
pub(crate) fn checkbox_of(ui: &mut Ui, name: &str, on: &mut bool, mixed: bool) -> Response {
    let side = size::CHECKBOX;
    let (rect, mut response) = ui.allocate_exact_size(vec2(side, size::FIELD_H), Sense::click());
    let box_rect = Rect::from_center_size(rect.center(), vec2(side, side));
    if response.clicked() {
        *on = mixed || !*on;
        response.mark_changed();
    }
    let checked = *on && !(mixed && !response.clicked());
    #[cfg(test)]
    super::test_window::note(&response, name);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, checked, name));
    if ui.is_rect_visible(rect) {
        draw_checkbox(ui, box_rect, &response, checked, mixed);
    }
    response
}

/// A checkbox with its words after it, the whole row a card's width, as
/// Solis's: for a setting whose name is too long for a row's label. A
/// click on the box or the words flips it. Whether it was changed.
pub(crate) fn checkbox_row(ui: &mut Ui, label: &str, on: &mut bool) -> Response {
    let side = size::CHECKBOX;
    let width = ui.available_width().max(side);
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, size::FIELD_H), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    #[cfg(test)]
    super::test_window::note(&response, label);
    let enabled = ui.is_enabled();
    let checked = *on;
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, checked, label));
    if ui.is_rect_visible(rect) {
        let box_rect = Rect::from_center_size(
            egui::pos2(rect.left() + side / 2.0, rect.center().y),
            vec2(side, side),
        );
        draw_checkbox(ui, box_rect, &response, checked, false);
        let room = Rect::from_min_max(
            egui::pos2(box_rect.right() + size::GAP, rect.top()),
            rect.right_bottom(),
        );
        words_cut(
            ui,
            room,
            Align2::LEFT_CENTER,
            label,
            text::row(),
            colour::TEXT_BODY,
        );
    }
    response
}

/// A checkbox's box in `box_rect`: filled with the accent and ticked when
/// `checked`, an outline otherwise (with a dash if `mixed`), and the ring
/// when it has the focus.
fn draw_checkbox(ui: &Ui, box_rect: Rect, response: &Response, checked: bool, mixed: bool) {
    tick_box(ui.painter(), box_rect, checked, response.hovered());
    if !checked && mixed && !response.clicked() {
        let half = size::CHECKBOX / 4.0;
        ui.painter().hline(
            (box_rect.center().x - half)..=(box_rect.center().x + half),
            box_rect.center().y,
            Stroke::new(2.0 * size::LINE, colour::TEXT_PRIMARY),
        );
    }
    let radius = CornerRadius::same(size::radius::SMALL - 1);
    super::widgets::focus_ring(ui, box_rect.expand(2.0), response, radius);
}

/// A checkbox's box alone, drawn in `box_rect`: for a table's cell, whose
/// clicks are the grid's.
pub(crate) fn tick_box(painter: &egui::Painter, box_rect: Rect, checked: bool, lit: bool) {
    let radius = CornerRadius::same(size::radius::SMALL - 1);
    if checked {
        painter.rect_filled(box_rect, radius, colour::ACCENT);
        let mark = box_rect.shrink(1.0);
        icons::icon(painter, mark, Icon::Check, colour::ON_ACCENT);
    } else {
        // Off, its outline stands out from the dark around it (at least 3
        // to 1), brighter under the pointer.
        let edge = if lit {
            colour::TEXT_BODY
        } else {
            colour::TEXT_META
        };
        let line = Stroke::new(size::LINE, edge);
        painter.rect_stroke(box_rect, radius, line, StrokeKind::Inside);
    }
}

/// The layers something is on (`bits`, layer 1 the lowest bit), as
/// sixteen small numbered squares in two rows of eight, each turned on
/// and off by a click: on, filled with the accent. Pointed at, a square
/// says its number and its name from `names` (layer 1's first), if it has
/// one. Each square is found by its name, "Layer 1" to "Layer 16". Whether
/// it changed.
pub(crate) fn layers(ui: &mut Ui, bits: &mut u16, names: &[String]) -> bool {
    const ACROSS: usize = 8;
    let gap = 2.0;
    let side = ((ui.available_width() - gap * (ACROSS as f32 - 1.0)) / ACROSS as f32)
        .clamp(12.0, size::FIELD_H - 4.0);
    let mut changed = false;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for row in 0..2 {
            ui.horizontal(|ui| {
                for n in row * ACROSS..(row + 1) * ACROSS {
                    let bit = 1u16 << n;
                    let name = format!("Layer {}", n + 1);
                    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
                    let shown = match names.get(n).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                        Some(called) => format!("{} · {called}", n + 1),
                        None => name.clone(),
                    };
                    let response =
                        response.on_hover_text(format!("{shown}\nDouble-click: only this layer"));
                    if response.clicked() {
                        *bits ^= bit;
                        changed = true;
                    }
                    // A double-click (whose first click ticked or unticked
                    // it) leaves this layer alone.
                    if response.double_clicked() {
                        *bits = bit;
                        changed = true;
                    }
                    response.context_menu(|ui| {
                        ui.set_width(size::FILE_MENU_W);
                        let only = format!("Only layer {}", n + 1);
                        for (label, now) in [
                            (only.as_str(), bit),
                            ("Every layer", u16::MAX),
                            ("No layer", 0),
                        ] {
                            if super::widgets::menu_row(ui, label, "").clicked() {
                                *bits = now;
                                changed = true;
                                ui.close();
                            }
                        }
                    });
                    let on = *bits & bit != 0;
                    #[cfg(test)]
                    super::test_window::note(&response, &name);
                    let enabled = ui.is_enabled();
                    response.widget_info(|| {
                        WidgetInfo::selected(WidgetType::Checkbox, enabled, on, &name)
                    });
                    if ui.is_rect_visible(rect) {
                        let radius = CornerRadius::same(size::radius::SMALL - 1);
                        let ink = if on {
                            ui.painter().rect_filled(rect, radius, colour::ACCENT);
                            colour::ON_ACCENT
                        } else {
                            let edge = if response.hovered() {
                                colour::TEXT_BODY
                            } else {
                                colour::FIELD_BORDER
                            };
                            ui.painter().rect_filled(rect, radius, colour::FIELD);
                            ui.painter().rect_stroke(
                                rect,
                                radius,
                                Stroke::new(size::LINE, edge),
                                StrokeKind::Inside,
                            );
                            colour::TEXT_META
                        };
                        words(
                            ui,
                            rect,
                            Align2::CENTER_CENTER,
                            &(n + 1).to_string(),
                            text::regular(10.0),
                            ink,
                        );
                        super::widgets::focus_ring(ui, rect.expand(2.0), &response, radius);
                    }
                }
            });
        }
    });
    changed
}

/// A colour's box: a swatch of `rgba` (each 0 to 1) and its hex, which
/// opens a colour picker under it. Whether it changed, and whether its
/// picker is still open (a change isn't finished while it is).
///
/// Standing for several things whose colours differ (`mixed`), it says
/// "Mixed" instead of a hex.
pub(crate) fn colour_box(
    ui: &mut Ui,
    name: &str,
    rgba: &mut [f32; 4],
    mixed: bool,
) -> (bool, bool) {
    colour_box_opening(ui, name, rgba, mixed, false)
}

/// [`colour_box`], its picker opened now if `open_now` (as a toggle that
/// shows it is ticked, so the colour is chosen straight away).
pub(crate) fn colour_box_opening(
    ui: &mut Ui,
    name: &str,
    rgba: &mut [f32; 4],
    mixed: bool,
    open_now: bool,
) -> (bool, bool) {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(vec2(width.max(0.0), size::FIELD_H), Sense::click());
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let shown =
        Color32::from_rgba_unmultiplied(byte(rgba[0]), byte(rgba[1]), byte(rgba[2]), byte(rgba[3]));
    let hex = if mixed {
        "Mixed".to_string()
    } else {
        // As it is, not darkened by how see-through it is.
        let [r, g, b, _] = rgba.map(byte);
        format!("#{r:02X}{g:02X}{b:02X}")
    };
    named(&response, WidgetType::ColorButton, name, &hex);
    let popup_id = response.id.with("picker");
    if open_now {
        egui::Popup::open_id(ui.ctx(), popup_id);
    }
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    if ui.is_rect_visible(rect) {
        paint_box(ui, rect, open);
        let room = rect.shrink2(vec2(size::FIELD_PAD, 0.0));
        let swatch = Rect::from_min_size(
            pos2(room.left(), rect.center().y - size::SWATCH / 2.0),
            vec2(size::SWATCH, size::SWATCH),
        );
        ui.painter()
            .rect_filled(swatch, CornerRadius::same(size::radius::SMALL - 1), shown);
        let words_at = Rect::from_min_max(pos2(swatch.right() + size::GAP, rect.top()), room.max);
        words(
            ui,
            words_at,
            Align2::LEFT_CENTER,
            &hex,
            text::row(),
            colour::TEXT_PRIMARY,
        );
    }
    let mut changed = false;
    egui::Popup::menu(&response)
        .id(popup_id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            // Room round the picker, so the rings at its edges show whole.
            egui::Frame::new()
                .inner_margin(egui::Margin::same(size::PICKER_PAD as i8))
                .show(ui, |ui| {
                    changed = super::colour_picker::picker(ui, popup_id, rgba);
                });
        });
    (changed, egui::Popup::is_id_open(ui.ctx(), popup_id))
}

/// A small square button with `icon` alone, lit under the pointer. `name`
/// says what it does: shown on hover, and said by screen readers.
pub(crate) fn icon_button(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    let side = size::ICON_BUTTON;
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, name));
    #[cfg(test)]
    super::test_window::note(&response, name);
    if ui.is_rect_visible(rect) {
        let ink = if !enabled {
            colour::TEXT_FAINT
        } else if response.hovered() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(size::radius::CONTROL),
                colour::HOVER,
            );
            colour::TEXT_PRIMARY
        } else {
            colour::TEXT_LABEL
        };
        let spot = Rect::from_center_size(rect.center(), vec2(size::ICON_SMALL, size::ICON_SMALL));
        icons::icon(ui.painter(), spot, icon, ink);
        super::widgets::focus_ring(
            ui,
            rect,
            &response,
            CornerRadius::same(size::radius::CONTROL),
        );
    }
    #[cfg(test)]
    super::test_window::note(&response, name);
    response.on_hover_text(name)
}

/// What became of a name being renamed in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Renamed {
    /// Still being typed.
    Typing,
    /// Enter, or a click elsewhere: keep the new name (already trimmed,
    /// and only if it's not empty and differs).
    Keep(String),
    /// Esc, or a new name that's empty or the same: leave it as it was.
    Leave,
}

/// A name renamed in place over `rect`: a field with the name in it, all
/// of it chosen at first so typing replaces it. Enter or a click elsewhere
/// keeps it; Esc leaves it as it was. The same in every list. `typed` is
/// kept by the caller between frames; `first` is true on the frame the
/// renaming starts.
pub(crate) fn rename_in(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    was: &str,
    typed: &mut String,
    first: bool,
) -> Renamed {
    let (enter, escape) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    paint_box(ui, rect, true);
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(size::FIELD_PAD - 2.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    plain_editing(&mut inner);
    let mut output = egui::TextEdit::singleline(typed)
        .id(id)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .font(text::row())
        .text_color(colour::TEXT_PRIMARY)
        .desired_width(f32::INFINITY)
        .show(&mut inner);
    named(
        &output.response.response,
        WidgetType::TextEdit,
        "New name",
        typed,
    );
    if first {
        output.response.response.request_focus();
        let all = egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(typed.chars().count()),
        );
        output.state.cursor.set_char_range(Some(all));
        output.state.store(ui.ctx(), id);
    }
    if escape {
        Renamed::Leave
    } else if enter || (!first && output.response.response.lost_focus()) {
        kept_name(was, typed)
    } else {
        Renamed::Typing
    }
}

/// What a finished rename keeps: the typed name trimmed, unless it's
/// empty or what it was.
pub(crate) fn kept_name(was: &str, typed: &str) -> Renamed {
    let typed = typed.trim();
    if typed.is_empty() || typed == was {
        Renamed::Leave
    } else {
        Renamed::Keep(typed.to_string())
    }
}

/// Nine places on a box, to pin something to: three by three, the `chosen`
/// one lit, counted along each row from the top left. Whether another was
/// clicked.
pub(crate) fn pin_pad(ui: &mut Ui, name: &str, chosen: &mut usize, places: [&str; 9]) -> bool {
    let step = size::PIN_CELL + size::PIN_GAP;
    let side = 3.0 * step + size::PIN_GAP;
    let (pad, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    paint_box(ui, pad, false);
    let before = *chosen;
    for (n, place) in places.into_iter().enumerate() {
        let at = vec2((n % 3) as f32, (n / 3) as f32) * step;
        let corner = pad.min + vec2(size::PIN_GAP, size::PIN_GAP) + at;
        let cell = Rect::from_min_size(corner, vec2(size::PIN_CELL, size::PIN_CELL));
        let id = ui.id().with((name, place));
        let response = ui.interact(cell, id, Sense::click()).on_hover_text(place);
        #[cfg(test)]
        super::test_window::note(&response, &format!("{name}: {place}"));
        if response.clicked() {
            *chosen = n;
        }
        let on = *chosen == n;
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled(), on, place)
        });
        let (fill, dot) = if on {
            (colour::ACCENT, colour::ON_ACCENT)
        } else if response.hovered() {
            (colour::PRESSED, colour::TEXT_BODY)
        } else {
            (colour::HOVER, colour::TEXT_FAINT)
        };
        let round = CornerRadius::same(size::radius::SMALL);
        ui.painter().rect_filled(cell, round, fill);
        let dot_side = size::PIN_CELL / 3.5;
        let spot = Rect::from_center_size(cell.center(), vec2(dot_side, dot_side));
        ui.painter().rect_filled(spot, 1.0, dot);
    }
    *chosen != before
}

/// A slider for `value` within `low..=high`, as wide as the room given, as
/// Solis's: a thin track filled with the accent up to a round light knob.
/// Dragging or clicking moves the knob, as do the arrow keys while it holds
/// the keyboard (fifty presses end to end). A value outside the range (set
/// in code) shows at the slider's end, and changes only when moved. `name`
/// is what it sets.
pub(crate) fn slider(ui: &mut Ui, name: &str, value: &mut f64, low: f64, high: f64) -> Response {
    let span = (high - low).max(f64::EPSILON);
    let wanted = vec2(
        ui.available_width().max(size::SLIDER_KNOB * 2.0),
        size::FIELD_H,
    );
    let (rect, mut response) = ui.allocate_exact_size(wanted, Sense::click_and_drag());
    let reach = size::SLIDER_KNOB / 2.0;
    let (from, to) = (rect.left() + reach, rect.right() - reach);
    let before = *value;
    if let Some(pointer) = response.interact_pointer_pos() {
        let share = f64::from((pointer.x - from) / (to - from).max(1.0)).clamp(0.0, 1.0);
        *value = low + share * span;
    }
    if response.has_focus() {
        let step = ui.input(|i| {
            i32::from(i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp))
                - i32::from(
                    i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown),
                )
        });
        if step != 0 {
            *value = (value.clamp(low, high) + f64::from(step) * span / 50.0).clamp(low, high);
        }
    }
    if *value != before {
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), *value, name));
    #[cfg(test)]
    super::test_window::note(&response, &format!("{name} slider"));
    if ui.is_rect_visible(rect) {
        let share = ((value.clamp(low, high) - low) / span) as f32;
        let knob = egui::pos2(from + share * (to - from), rect.center().y);
        let track = Rect::from_center_size(rect.center(), vec2(rect.width(), size::SLIDER_TRACK));
        let round = CornerRadius::same((size::SLIDER_TRACK / 2.0) as u8);
        let painter = ui.painter();
        painter.rect_filled(track, round, colour::FIELD_BORDER);
        let filled = Rect::from_min_max(track.min, egui::pos2(knob.x, track.bottom()));
        painter.rect_filled(filled, round, colour::ACCENT);
        let knob_fill = if response.hovered() || response.dragged() {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_PRIMARY
        };
        painter.circle_filled(knob, reach, knob_fill);
        let ring = Rect::from_center_size(knob, vec2(size::SLIDER_KNOB, size::SLIDER_KNOB));
        super::widgets::focus_ring(ui, ring, &response, CornerRadius::same(reach as u8));
    }
    response
}

/// A heading over a group of a card's rows, in small capitals, with a thin
/// line above it, as Solis's.
pub(crate) fn group_heading(ui: &mut Ui, title: &str) {
    ui.add_space(size::ROW_GAP);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), size::LINE), Sense::hover());
    ui.painter()
        .rect_filled(line, CornerRadius::ZERO, colour::LINE);
    ui.add_space(size::ROW_GAP);
    super::widgets::label(ui, &title.to_uppercase(), text::small(), colour::TEXT_META);
}

/// A settings page's section heading, in small capitals with room above
/// it, as Solis's settings pages have.
pub(crate) fn section_caps(ui: &mut Ui, title: &str) {
    ui.add_space(size::SECTION_GAP);
    ui.horizontal(|ui| {
        ui.add_space(size::SETTING_INDENT);
        super::widgets::label(ui, &title.to_uppercase(), text::small(), colour::TEXT_META);
    });
}

/// One setting on a settings page, as Solis's: its `name` (a Reset after
/// it while it's `changed`) with a line `about` it under, its `control`
/// in a column at the right, a dot in the margin while it's changed from
/// how a new project has it, and a line under the row. Whether Reset was
/// clicked.
pub(crate) fn setting_row(
    ui: &mut Ui,
    name: &str,
    about: &str,
    changed: bool,
    control: impl FnOnce(&mut Ui),
) -> bool {
    let mut reset = false;
    let width = ui.available_width();
    let top = ui.cursor().top();
    ui.add_space(size::SETTING_PAD);
    let row = ui.horizontal(|ui| {
        ui.add_space(size::SETTING_INDENT);
        let words_w =
            (width - size::SETTING_INDENT - size::SETTING_CONTROL_W - 2.0 * size::GAP).max(120.0);
        ui.allocate_ui_with_layout(vec2(words_w, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(words_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                super::widgets::label(ui, name, text::setting_name(), colour::TEXT_PRIMARY);
                if changed {
                    let link = super::widgets::clickable_words(ui, "Reset", colour::ACCENT);
                    reset = link
                        .on_hover_text("Put it back as a new project has it")
                        .clicked();
                }
            });
            if !about.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(about)
                            .font(text::setting_hint())
                            .color(colour::TEXT_META),
                    )
                    .selectable(false)
                    .wrap(),
                );
            }
        });
        let left = ui.available_width() - size::SETTING_CONTROL_W;
        if left > 0.0 {
            ui.add_space(left);
        }
        ui.allocate_ui_with_layout(
            vec2(size::SETTING_CONTROL_W, size::FIELD_H),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(size::SETTING_CONTROL_W);
                control(ui);
            },
        );
    });
    ui.add_space(size::SETTING_PAD);
    if changed {
        let at = pos2(
            row.response.rect.left() + size::SETTING_DOT / 2.0,
            top + size::SETTING_PAD + 8.0,
        );
        ui.painter()
            .circle_filled(at, size::SETTING_DOT / 2.0, colour::ACCENT);
    }
    let (line, _) = ui.allocate_exact_size(vec2(width, size::LINE), Sense::hover());
    ui.painter().rect_filled(
        line.with_min_x(line.left() + size::SETTING_INDENT),
        CornerRadius::ZERO,
        colour::LINE,
    );
    reset
}

/// A quiet line under a row, lined up with its field: a field's tip, or
/// its range.
pub(crate) fn tip_line(ui: &mut Ui, words: &str) {
    ui.horizontal(|ui| {
        ui.add_space(size::FIELD_LABEL_W + size::GAP);
        ui.add(
            egui::Label::new(
                egui::RichText::new(words)
                    .font(text::small())
                    .color(colour::TEXT_META),
            )
            .wrap(),
        );
    });
}

/// Small words that wrap, the width of a card, in `ink`: what's wrong
/// with the row above and how to fix it, in the error's red.
pub(crate) fn tip_line_in(ui: &mut Ui, words: &str, ink: Color32) {
    ui.add(
        egui::Label::new(egui::RichText::new(words).font(text::small()).color(ink))
            .wrap()
            .selectable(false),
    );
}

/// A card in Properties: a lifted box with its title, holding a few rows.
pub(crate) fn card<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(colour::CARD)
        .stroke(Stroke::new(size::LINE, colour::CARD_BORDER))
        .corner_radius(CornerRadius::same(size::radius::CARD))
        .inner_margin(Margin::same(size::PANEL_CARD_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = size::ROW_GAP;
            super::widgets::label(ui, title, text::card_title(), colour::TEXT_PRIMARY);
            ui.add_space(size::ROW_GAP);
            add(ui)
        })
        .inner
}

/// A card with a quiet `note` at its title's right instead of a menu: a
/// card shown for something else than what's picked (the path a
/// follower follows, say), saying what it's on.
pub(crate) fn card_with_note<R>(
    ui: &mut Ui,
    title: &str,
    note: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    Frame::new()
        .fill(colour::CARD)
        .stroke(Stroke::new(size::LINE, colour::CARD_BORDER))
        .corner_radius(CornerRadius::same(size::radius::CARD))
        .inner_margin(Margin::same(size::PANEL_CARD_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = size::ROW_GAP;
            ui.horizontal(|ui| {
                super::widgets::label(ui, title, text::card_title(), colour::TEXT_PRIMARY);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    super::widgets::shortened(ui, note, text::row(), colour::TEXT_META);
                });
            });
            add(ui)
        })
        .inner
}

/// A card with an off/on switch at its title's right (`words`: the off
/// and on choices), outlined in the accent while on: a card that turns a
/// way of working on and off (editing collision, say) with its own rows
/// under it. Whether the switch was flipped, and its insides' answer.
pub(crate) fn card_with_switch<R>(
    ui: &mut Ui,
    title: &str,
    on: &mut bool,
    words: [&str; 2],
    add: impl FnOnce(&mut Ui) -> R,
) -> (bool, R) {
    let border = if *on {
        colour::ACCENT
    } else {
        colour::CARD_BORDER
    };
    Frame::new()
        .fill(colour::CARD)
        .stroke(Stroke::new(size::LINE, border))
        .corner_radius(CornerRadius::same(size::radius::CARD))
        .inner_margin(Margin::same(size::PANEL_CARD_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = size::ROW_GAP;
            let mut flipped = false;
            ui.horizontal(|ui| {
                super::widgets::label(ui, title, text::card_title(), colour::TEXT_PRIMARY);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    flipped = super::widgets::segmented(
                        ui,
                        title,
                        on,
                        &[(false, words[0]), (true, words[1])],
                    );
                });
            });
            (flipped, add(ui))
        })
        .inner
}

/// A card with a ⋯ at its title's right, as Solis's: `menu` fills the menu
/// it opens (a card's rare actions, such as Remove), so the card itself
/// shows values, not buttons.
pub(crate) fn card_with_menu<R: Default>(
    ui: &mut Ui,
    title: &str,
    menu: impl FnOnce(&mut Ui),
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    // Never folded, so its insides always draw.
    let (inner, _, _) = card_framed(ui, title, None, menu, |ui| Some(add(ui)));
    inner.unwrap_or_default()
}

/// A [`card_with_menu`] that folds: a chevron before its title, a click
/// on the title row folding it to that row or opening it again (kept
/// per card while the editor runs). Its insides' answer, the default
/// while folded; its title row, to drag it by; and the whole card.
pub(crate) fn card_folding<R: Default>(
    ui: &mut Ui,
    title: &str,
    menu: impl FnOnce(&mut Ui),
    add: impl FnOnce(&mut Ui) -> R,
) -> (R, Response, Rect) {
    let id = ui.id().with(("card folded", title));
    let (inner, row, rect) = card_framed(ui, title, Some(id), menu, |ui| Some(add(ui)));
    (inner.unwrap_or_default(), row, rect)
}

/// A card of settings few need, folded to its title until it's clicked
/// (kept while the editor runs).
pub(crate) fn card_put_away(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let id = ui.id().with(("card opened", title));
    let open = ui.data(|d| d.get_temp::<bool>(id)) == Some(true);
    Frame::new()
        .fill(colour::CARD)
        .stroke(Stroke::new(size::LINE, colour::CARD_BORDER))
        .corner_radius(CornerRadius::same(size::radius::CARD))
        .inner_margin(Margin::same(size::PANEL_CARD_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = size::ROW_GAP;
            let wanted = vec2(ui.available_width(), size::ICON_BUTTON);
            let (head, response) = ui.allocate_exact_size(wanted, Sense::click());
            named(&response, WidgetType::Button, title, "");
            let spot = Rect::from_center_size(
                pos2(head.left() + size::ICON_SMALL / 2.0, head.center().y),
                vec2(size::ICON_SMALL, size::ICON_SMALL),
            );
            let chevron = if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            };
            icons::icon(ui.painter(), spot, chevron, colour::TEXT_META);
            let room = head.with_min_x(spot.right() + size::GAP);
            let ink = if response.hovered() {
                colour::TEXT_EMPHASIS
            } else {
                colour::TEXT_PRIMARY
            };
            words(
                ui,
                room,
                Align2::LEFT_CENTER,
                title,
                text::card_title(),
                ink,
            );
            if response.clicked() {
                ui.data_mut(|d| d.insert_temp(id, !open));
            }
            if open {
                add(ui);
            }
        });
}

/// A card's frame and title row, with its ⋯ menu, the same menu on a
/// right-click on the title row; folding by `fold` (the memory it's kept
/// under) when given. Its insides' answer (none while folded), its title
/// row and the whole card.
fn card_framed<R>(
    ui: &mut Ui,
    title: &str,
    fold: Option<egui::Id>,
    menu: impl FnOnce(&mut Ui),
    add: impl FnOnce(&mut Ui) -> Option<R>,
) -> (Option<R>, Response, Rect) {
    let folded = fold.is_some_and(|id| ui.data(|d| d.get_temp::<bool>(id)) == Some(true));
    let mut menu = Some(menu);
    let shown = Frame::new()
        .fill(colour::CARD)
        .stroke(Stroke::new(size::LINE, colour::CARD_BORDER))
        .corner_radius(CornerRadius::same(size::radius::CARD))
        .inner_margin(Margin::same(size::PANEL_CARD_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = size::ROW_GAP;
            let head = ui.horizontal(|ui| {
                if fold.is_some() {
                    let (spot, _) = ui.allocate_exact_size(
                        vec2(size::ICON_SMALL, size::ICON_SMALL),
                        Sense::hover(),
                    );
                    let chevron = if folded {
                        Icon::ChevronRight
                    } else {
                        Icon::ChevronDown
                    };
                    icons::icon(ui.painter(), spot, chevron, colour::TEXT_META);
                }
                super::widgets::label(ui, title, text::card_title(), colour::TEXT_PRIMARY);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let more = icon_button(ui, Icon::More, &format!("{title}'s menu"));
                    egui::Popup::menu(&more).show(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.set_width(size::FILE_MENU_W);
                        if let Some(menu) = menu.take() {
                            menu(ui);
                        }
                    });
                });
            });
            // The title row: a right-click opens the menu, a click folds.
            // Short of the ⋯, which keeps its own clicks.
            let head_rect = head.response.rect;
            let row_rect = head_rect.with_max_x(head_rect.right() - size::ICON_BUTTON - size::GAP);
            let sense = if fold.is_some() {
                Sense::click_and_drag()
            } else {
                Sense::click()
            };
            let row = ui.interact(row_rect, ui.id().with(("card head", title)), sense);
            row.context_menu(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(size::FILE_MENU_W);
                if let Some(menu) = menu.take() {
                    menu(ui);
                }
            });
            if let Some(id) = fold
                && row.clicked()
            {
                ui.data_mut(|d| d.insert_temp(id, !folded));
            }
            let inner = if folded { None } else { add(ui) };
            (inner, row)
        });
    let ((inner, row), rect) = (shown.inner, shown.response.rect);
    (inner, row, rect)
}

/// A row of a card: its `label` on the left, in a column of its own, and
/// what `add` puts in on the right.
pub(crate) fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    row_from(ui, label, egui::Align::Center, add)
}

/// A [`row`] of something taller than a field, its label at its top.
pub(crate) fn tall_row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    row_from(ui, label, egui::Align::Min, add)
}

fn row_from<R>(ui: &mut Ui, label: &str, align: egui::Align, add: impl FnOnce(&mut Ui) -> R) -> R {
    let wanted = vec2(ui.available_width(), size::FIELD_H);
    let across = Layout::left_to_right(align);
    ui.allocate_ui_with_layout(wanted, across, |ui| {
        ui.spacing_mut().item_spacing.x = size::GAP;
        let (rect, response) =
            ui.allocate_exact_size(vec2(size::FIELD_LABEL_W, size::FIELD_H), Sense::hover());
        if width_of(ui, label, text::row()) > rect.width() {
            response.on_hover_text(label);
        }
        let (font, ink) = (text::row(), colour::TEXT_LABEL);
        super::widgets::words_cut(ui, rect, Align2::LEFT_CENTER, label, font, ink);
        add(ui)
    })
    .inner
}

/// A row of a card for a field of game code called `name`: labelled in
/// words (`goldenEvery` is "Golden every"), its code name said when the
/// label is pointed at.
pub(crate) fn code_row<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP;
        let (rect, response) =
            ui.allocate_exact_size(vec2(size::FIELD_LABEL_W, size::FIELD_H), Sense::hover());
        let label = spoken(name);
        let label_w = width_of(ui, &label, text::row());
        let shown = if label_w > rect.width() {
            "…"
        } else {
            label.as_str()
        };
        words(
            ui,
            rect,
            Align2::LEFT_CENTER,
            shown,
            text::row(),
            colour::TEXT_LABEL,
        );
        response.on_hover_text(format!("{label}: `{name}` in code"));
        add(ui)
    })
    .inner
}

/// A code name in words: each new word at a capital or a number, the
/// first with a capital and the rest small, a run of capitals kept
/// (`goldenEvery` is "Golden every", `maxHP` is "Max HP", `slot2` is
/// "Slot 2", `_hidden` is "Hidden").
pub(crate) fn spoken(name: &str) -> String {
    let letters: Vec<char> = name.chars().filter(|c| *c != '_').collect();
    let mut words: Vec<String> = Vec::new();
    for (at, c) in letters.iter().enumerate() {
        let before = at.checked_sub(1).map(|b| letters[b]);
        let after = letters.get(at + 1);
        let starts = match before {
            None => true,
            Some(b) => {
                (c.is_ascii_uppercase()
                    && (b.is_ascii_lowercase()
                        || b.is_ascii_digit()
                        || after.is_some_and(char::is_ascii_lowercase) && b.is_ascii_uppercase()))
                    || (c.is_ascii_digit() && !b.is_ascii_digit())
                    || (c.is_ascii_alphabetic() && b.is_ascii_digit())
            }
        };
        if starts || words.is_empty() {
            words.push(String::new());
        }
        if let Some(word) = words.last_mut() {
            word.push(*c);
        }
    }
    let shown: Vec<String> = words
        .iter()
        .enumerate()
        .map(|(n, w)| {
            let capitals = w.len() > 1 && w.chars().all(|c| c.is_ascii_uppercase());
            if capitals || w.chars().all(|c| c.is_ascii_digit()) {
                w.clone()
            } else if n == 0 {
                let mut cs = w.chars();
                cs.next()
                    .map(|f| f.to_ascii_uppercase().to_string() + &cs.as_str().to_lowercase())
                    .unwrap_or_default()
            } else {
                w.to_lowercase()
            }
        })
        .collect();
    shown.join(" ")
}

/// A handle to drag from: `icon` in a field-high square that lights up
/// under the pointer, with a hand to grab it. `name` says what dragging
/// it does.
pub(crate) fn drag_handle(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(size::FIELD_H, size::FIELD_H), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name));
    #[cfg(test)]
    super::test_window::note(&response, name);
    let response = response
        .on_hover_text(name)
        .on_hover_cursor(egui::CursorIcon::Grab);
    if ui.is_rect_visible(rect) {
        let lit = response.hovered() || response.dragged();
        if lit {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(size::radius::SMALL), colour::HOVER);
        }
        let ink = if lit {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_LABEL
        };
        let spot = Rect::from_center_size(rect.center(), vec2(size::ICON_SMALL, size::ICON_SMALL));
        icons::icon(ui.painter(), spot, icon, ink);
    }
    response
}

/// A bar that stays over the view until it's closed: `icon` in the
/// error's red, `words_said` cut with … where they run out, an accent
/// `action` and an ×, on a card with a red edge, filling `bar`. Whether
/// the action and the × were clicked.
pub(crate) fn alert_bar(
    ui: &mut Ui,
    bar: Rect,
    icon: Icon,
    words_said: &str,
    action: &str,
) -> (bool, bool) {
    let painter = ui.painter();
    let radius = CornerRadius::same(size::radius::CARD);
    painter.rect_filled(bar, radius, colour::CARD);
    painter.rect_stroke(
        bar,
        radius,
        Stroke::new(
            size::LINE,
            super::theme::mix(colour::ERROR, colour::CARD, 0.5),
        ),
        StrokeKind::Inside,
    );
    let room = bar.shrink2(vec2(size::GAP + 2.0, 0.0));
    let spot = Rect::from_min_size(
        pos2(room.left(), room.center().y - size::ICON_SMALL / 2.0),
        vec2(size::ICON_SMALL, size::ICON_SMALL),
    );
    icons::icon(painter, spot, icon, colour::ERROR);
    let close = Rect::from_center_size(
        pos2(room.right() - size::FIELD_H / 2.0, room.center().y),
        vec2(size::FIELD_H, size::FIELD_H),
    );
    let font = text::row();
    let action_w = width_of(ui, action, font.clone()) + 2.0 * size::GAP;
    let act = Rect::from_center_size(
        pos2(close.left() - size::GAP - action_w / 2.0, room.center().y),
        vec2(action_w, size::FIELD_H),
    );
    let said = Rect::from_min_max(
        pos2(spot.right() + size::GAP, room.top()),
        pos2(act.left() - size::GAP, room.bottom()),
    );
    words_cut(
        ui,
        said,
        Align2::LEFT_CENTER,
        words_said,
        font.clone(),
        colour::TEXT_PRIMARY,
    );
    let shown = ui.interact(act, ui.id().with(("alert", action)), Sense::click());
    shown.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, action));
    #[cfg(test)]
    super::test_window::note(&shown, action);
    let shut = ui.interact(close, ui.id().with(("alert", "close")), Sense::click());
    shut.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Close"));
    #[cfg(test)]
    super::test_window::note(&shut, "Close");
    let painter = ui.painter();
    if shown.hovered() {
        painter.rect_filled(act, CornerRadius::same(size::radius::SMALL), colour::HOVER);
    }
    words(ui, act, Align2::CENTER_CENTER, action, font, colour::ACCENT);
    let ink = if shut.hovered() {
        colour::TEXT_EMPHASIS
    } else {
        colour::TEXT_FAINT
    };
    let x = Rect::from_center_size(close.center(), vec2(size::ICON_SMALL, size::ICON_SMALL));
    icons::icon(painter, x, Icon::Close, ink);
    (shown.clicked(), shut.clicked())
}

/// A link's row, as the Links tab shows it: a tinted chip naming its event
/// in `chip_ink`, an arrow, then `rest` (words, each in its ink), cut with …
/// where they run out of room; an × at its right end when `removable`; a
/// light red wash and a warning mark when `broken`. `name` is what the row
/// is, for the × and for tests. The row's response (it can be clicked),
/// and whether the × was clicked.
pub(crate) fn link_row(
    ui: &mut Ui,
    chip: &str,
    chip_ink: Color32,
    rest: &[(&str, Color32)],
    broken: bool,
    removable: bool,
    name: &str,
) -> (Response, bool) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), size::FIELD_H), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name));
    #[cfg(test)]
    super::test_window::note(&response, name);
    let close = Rect::from_center_size(
        pos2(rect.right() - size::ICON_SMALL, rect.center().y),
        vec2(size::FIELD_H, size::FIELD_H),
    );
    let x = removable.then(|| {
        let x = ui.interact(close, ui.id().with((name, "remove")), Sense::click());
        x.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), "Remove link"));
        #[cfg(test)]
        super::test_window::note(&x, &format!("Remove {name}"));
        x.on_hover_text("Remove this link")
    });
    let removed = x.as_ref().is_some_and(Response::clicked);
    if !ui.is_rect_visible(rect) {
        return (response, removed);
    }
    let painter = ui.painter();
    let radius = CornerRadius::same(size::radius::SMALL);
    if broken {
        painter.rect_filled(
            rect,
            radius,
            super::theme::mix(colour::ERROR, colour::CARD, 0.14),
        );
    } else if response.hovered() || x.as_ref().is_some_and(Response::hovered) {
        painter.rect_filled(rect, radius, colour::ROW_HOVER);
    }
    if let Some(x) = &x {
        let ink = if x.hovered() {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_FAINT
        };
        let spot = Rect::from_center_size(close.center(), vec2(size::ICON_SMALL, size::ICON_SMALL));
        icons::icon(painter, spot, Icon::Close, ink);
    }
    let mut left = rect.left() + size::GAP;
    if broken {
        let spot = Rect::from_min_size(
            pos2(left, rect.center().y - size::ICON_SMALL / 2.0),
            vec2(size::ICON_SMALL, size::ICON_SMALL),
        );
        icons::icon(painter, spot, Icon::Warning, colour::ERROR);
        left = spot.right() + size::GAP;
    }
    let end = if removable {
        close.left()
    } else {
        rect.right() - size::GAP
    };
    let font = text::row();
    let chip_w = (width_of(ui, chip, font.clone()) + 2.0 * size::GAP).min((end - left).max(0.0));
    let chip_rect = Rect::from_min_size(
        pos2(left, rect.center().y - size::FIELD_H * 0.36),
        vec2(chip_w, size::FIELD_H * 0.72),
    );
    painter.rect_filled(
        chip_rect,
        radius,
        super::theme::mix(chip_ink, colour::CARD, 0.18),
    );
    words_cut(
        ui,
        chip_rect.shrink2(vec2(size::GAP, 0.0)),
        Align2::LEFT_CENTER,
        chip,
        font.clone(),
        chip_ink,
    );
    left = chip_rect.right() + size::GAP;
    let arrow = "→";
    let arrow_w = width_of(ui, arrow, font.clone());
    if left + arrow_w < end {
        words(
            ui,
            Rect::from_min_max(pos2(left, rect.top()), pos2(end, rect.bottom())),
            Align2::LEFT_CENTER,
            arrow,
            font.clone(),
            colour::TEXT_FAINT,
        );
        left += arrow_w + size::GAP;
    }
    for (part, ink) in rest {
        if left >= end {
            break;
        }
        let w = width_of(ui, part, font.clone());
        let room = Rect::from_min_max(pos2(left, rect.top()), pos2(end, rect.bottom()));
        words_cut(ui, room, Align2::LEFT_CENTER, part, font.clone(), *ink);
        left += w + size::GAP;
    }
    (response, removed)
}

/// The widths of `n` fields side by side in the room left in `ui`, a gap
/// between each.
pub(crate) fn share_of(ui: &Ui, n: usize) -> f32 {
    let n = n.max(1) as f32;
    ((ui.available_width() - size::GAP * (n - 1.0)) / n).max(0.0)
}

#[cfg(test)]
#[path = "fields_tests.rs"]
mod tests;

/// A group's heading with a small × at its right; whether it was clicked.
pub(crate) fn heading_with_remove(ui: &mut Ui, title: &str, name: &str) -> bool {
    ui.add_space(size::ROW_GAP);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), size::LINE), Sense::hover());
    ui.painter().rect_filled(line, 0.0, colour::LINE);
    ui.horizontal(|ui| {
        super::widgets::label(ui, &title.to_uppercase(), text::small(), colour::TEXT_META);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            icon_button(ui, Icon::Close, name).clicked()
        })
        .inner
    })
    .inner
}
