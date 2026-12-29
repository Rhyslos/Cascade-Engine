//! The editor's frame, as the design lays it out, top to bottom: the tab
//! bar, the ribbon, then the slots (Level on the left and Properties on
//! the right, running full height, the centre between them with the
//! bottom panel under it), and the status bar. `place` is the plain
//! arithmetic of where each goes; the rest draws the frame's pieces that
//! every tab shares: a column's header, a document tab, a bottom panel's
//! tab, the status bar's dot, and the edges that drag.

use super::icons::{self, Icon};
use super::theme::{colour, size, text};
use super::widgets::{width_of, words};
use eframe::egui::{
    self, Align2, CornerRadius, CursorIcon, Id, Rect, Response, Sense, Stroke, Ui, WidgetInfo,
    WidgetType, pos2, vec2,
};

/// How wide the side slots are and how tall the bottom panel is, in
/// points, as dragged. Each is kept within its limits when placed, and
/// they're remembered between runs.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Sizes {
    /// The Level slot, on the left.
    pub(crate) left: f32,
    /// The Properties slot, on the right.
    pub(crate) right: f32,
    /// The bottom panel, under the centre.
    pub(crate) bottom: f32,
    /// Whether Properties' Hints card is turned off.
    #[serde(default)]
    pub(crate) hints_off: bool,
}

impl Default for Sizes {
    /// The design's: at 1440 by 900, the left slot is 250 points, the
    /// right 320 and the bottom panel 243.
    fn default() -> Self {
        Self {
            left: LEFT,
            right: RIGHT,
            bottom: BOTTOM,
            hints_off: false,
        }
    }
}

impl Sizes {
    /// These sizes, with any that isn't a number fit to use (as from a
    /// damaged settings file) put back to the standard one.
    pub(crate) fn sane(self) -> Self {
        let fit = |v: f32, standard: f32| {
            if v.is_finite() && v > 0.0 && v < 100_000.0 {
                v
            } else {
                standard
            }
        };
        Self {
            left: fit(self.left, LEFT),
            right: fit(self.right, RIGHT),
            bottom: fit(self.bottom, BOTTOM),
            hints_off: self.hints_off,
        }
    }
}

/// The standard sizes.
pub(crate) const LEFT: f32 = 250.0;
pub(crate) const RIGHT: f32 = 320.0;
pub(crate) const BOTTOM: f32 = 243.0;
/// The narrowest a side slot gets while there's room, and the least the
/// centre keeps.
pub(crate) const SIDE_MIN: f32 = 180.0;
pub(crate) const CENTRE_MIN_W: f32 = 240.0;
/// The shortest the bottom panel gets, and the least the view keeps over
/// it.
pub(crate) const BOTTOM_MIN: f32 = 80.0;
pub(crate) const VIEW_MIN_H: f32 = 120.0;

/// Where each part of the frame goes in a window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Places {
    pub(crate) ribbon: Rect,
    pub(crate) left: Rect,
    pub(crate) right: Rect,
    /// The centre: its document tabs and the view under them.
    pub(crate) centre: Rect,
    pub(crate) bottom: Rect,
    pub(crate) status: Rect,
    /// The sizes as they were placed, after their limits; the bottom
    /// panel's as it is open, however far it's folded.
    pub(crate) sizes: Sizes,
    /// How far open the bottom panel is: 1 open, 0 folded to its tab bar.
    pub(crate) open: f32,
}

/// Where everything goes in `room`, the slots as `sizes` asks within
/// their limits. A window too narrow for both side slots at their least
/// and the centre narrows the side slots alike; nothing is ever drawn
/// with a negative size.
#[cfg(test)]
pub(crate) fn place(room: Rect, sizes: &Sizes) -> Places {
    place_folding(room, sizes, 1.0)
}

/// [`place`], with the bottom panel `open` of the way open: 1 open, 0
/// folded to its tab bar, and between while it moves.
pub(crate) fn place_folding(room: Rect, sizes: &Sizes, open: f32) -> Places {
    let open = if open.is_finite() {
        open.clamp(0.0, 1.0)
    } else {
        1.0
    };
    // One bar across the top: the ribbon, its tools on the left, the
    // search and the project's and level's names at its right end.
    let top = room.top();
    let ribbon = Rect::from_min_max(
        room.min,
        pos2(
            room.right(),
            (top + size::RIBBON_H).min(room.bottom().max(top)),
        ),
    );
    let status_top = (room.bottom() - size::STATUS_BAR_H).max(ribbon.bottom());
    let status = Rect::from_min_max(pos2(room.left(), status_top), room.max);
    let middle = Rect::from_min_max(
        pos2(room.left(), ribbon.bottom()),
        pos2(room.right(), status_top),
    );

    // The two lines between the slots and the centre take a point each.
    let width = (middle.width() - 2.0 * size::LINE).max(0.0);
    let (mut left, mut right) = (
        clean(sizes.left, LEFT).max(SIDE_MIN),
        clean(sizes.right, RIGHT).max(SIDE_MIN),
    );
    // A side slot never takes the centre's least room.
    left = left.min((width - CENTRE_MIN_W - SIDE_MIN).max(SIDE_MIN));
    right = right.min((width - CENTRE_MIN_W - left).max(SIDE_MIN));
    let sides = left + right;
    let room_for_sides = (width - CENTRE_MIN_W).max(0.0);
    if sides > room_for_sides && sides > 0.0 {
        let share = room_for_sides / sides;
        left *= share;
        right *= share;
    }
    let left_rect = Rect::from_min_size(middle.min, vec2(left, middle.height()));
    let right_rect = Rect::from_min_max(pos2(middle.right() - right, middle.top()), middle.max);
    let centre_left = (left_rect.right() + size::LINE).min(middle.right());
    let centre_x = centre_left..=(right_rect.left() - size::LINE).max(centre_left);

    let height = middle.height();
    let most_bottom = (height - size::DOC_TAB_H - VIEW_MIN_H - size::LINE).max(0.0);
    let bottom = clean(sizes.bottom, BOTTOM).max(BOTTOM_MIN).min(most_bottom);
    let bar = size::BOTTOM_BAR_H.min(bottom);
    let shown = bar + (bottom - bar) * open;
    let bottom_rect = Rect::from_x_y_ranges(
        centre_x.clone(),
        (middle.bottom() - shown)..=middle.bottom(),
    );
    let centre = Rect::from_x_y_ranges(
        centre_x,
        middle.top()..=(bottom_rect.top() - size::LINE).max(middle.top()),
    );
    Places {
        ribbon,
        left: left_rect,
        right: right_rect,
        centre,
        bottom: bottom_rect,
        status,
        sizes: Sizes {
            left,
            right,
            bottom,
            hints_off: sizes.hints_off,
        },
        open,
    }
}

impl Places {
    /// These with the left slot shut, the centre and the bottom panel taking
    /// its room: for a page with nothing of its own to show there.
    pub(crate) fn without_left(mut self) -> Self {
        let from = self.left.left();
        self.left.set_right(from);
        self.centre.set_left(from);
        self.bottom.set_left(from);
        self
    }

    /// Whether the left slot is there.
    fn has_left(&self) -> bool {
        self.left.width() > 0.0
    }
}

/// `wanted`, or `standard` if it isn't a number.
fn clean(wanted: f32, standard: f32) -> f32 {
    if wanted.is_finite() { wanted } else { standard }
}

/// Paints the frame's lines: between the slots and the centre, and over
/// the bottom panel.
pub(crate) fn lines(ui: &Ui, places: &Places) {
    let painter = ui.painter();
    let ink = colour::LINE;
    let middle = places.left.y_range();
    if places.has_left() {
        painter.vline(
            places.left.right() + 0.5,
            middle,
            Stroke::new(size::LINE, ink),
        );
    }
    painter.vline(
        places.right.left() - 0.5,
        middle,
        Stroke::new(size::LINE, ink),
    );
    painter.hline(
        places.bottom.x_range(),
        places.bottom.top() - 0.5,
        Stroke::new(size::LINE, ink),
    );
    painter.hline(
        places.ribbon.x_range(),
        places.ribbon.bottom() - 0.5,
        Stroke::new(size::LINE, ink),
    );
}

/// Which edge of the frame is dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    /// The left slot's right edge.
    Left,
    /// The right slot's left edge.
    Right,
    /// The bottom panel's top edge.
    Bottom,
}

/// Lets the three edges be dragged: the pointer shows it can, the line
/// lights in the accent while held, and a double-click puts an edge back
/// to its standard place. Changes `sizes`.
pub(crate) fn drag_edges(ui: &Ui, places: &Places, sizes: &mut Sizes) {
    let reach = size::EDGE_REACH;
    let middle = places.left.y_range();
    let edges = [
        (
            Edge::Left,
            Rect::from_x_y_ranges(
                (places.left.right() - reach)..=(places.left.right() + reach),
                middle,
            ),
        ),
        (
            Edge::Right,
            Rect::from_x_y_ranges(
                (places.right.left() - reach)..=(places.right.left() + reach),
                middle,
            ),
        ),
        (
            Edge::Bottom,
            Rect::from_x_y_ranges(
                places.bottom.x_range(),
                (places.bottom.top() - reach)..=(places.bottom.top() + reach),
            ),
        ),
    ];
    for (edge, grip) in edges {
        // A folded or folding bottom panel's edge doesn't drag, nor a shut
        // left slot's.
        let is_there = match edge {
            Edge::Left => places.has_left(),
            Edge::Right => true,
            Edge::Bottom => places.open >= 1.0,
        };
        if !is_there {
            continue;
        }
        let response = ui.interact(
            grip,
            Id::new(("frame edge", edge as u8)),
            Sense::click_and_drag(),
        );
        let across = edge != Edge::Bottom;
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(if across {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::ResizeVertical
            });
        }
        if response.dragged() {
            let by = response.drag_delta();
            let painter = ui.painter();
            match edge {
                Edge::Left => {
                    sizes.left = places.sizes.left + by.x;
                    painter.vline(grip.center().x, middle, Stroke::new(2.0, colour::ACCENT));
                }
                Edge::Right => {
                    sizes.right = places.sizes.right - by.x;
                    painter.vline(grip.center().x, middle, Stroke::new(2.0, colour::ACCENT));
                }
                Edge::Bottom => {
                    sizes.bottom = places.sizes.bottom - by.y;
                    painter.hline(
                        grip.x_range(),
                        grip.center().y,
                        Stroke::new(2.0, colour::ACCENT),
                    );
                }
            }
        }
        if response.double_clicked() {
            match edge {
                Edge::Left => sizes.left = LEFT,
                Edge::Right => sizes.right = RIGHT,
                Edge::Bottom => sizes.bottom = BOTTOM,
            }
        }
    }
}

/// A side slot's or a panel's 30-point header over `rect`'s top: its
/// `title`, quiet words after it, and a count at the right if any. What's
/// left under the header.
pub(crate) fn column_head(ui: &Ui, rect: Rect, title: &str, quiet: &str, count: &str) -> Rect {
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), size::COLUMN_HEADER_H));
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, colour::PANEL);
    let room = head.shrink2(vec2(size::ROW_PAD, 0.0));
    words(
        ui,
        room,
        Align2::LEFT_CENTER,
        title,
        text::column_title(),
        colour::TEXT_PRIMARY,
    );
    if !quiet.is_empty() {
        let after = width_of(ui, title, text::column_title()) + size::GAP;
        let quiet_room = Rect::from_min_max(pos2(room.left() + after, room.top()), room.max);
        words(
            ui,
            quiet_room,
            Align2::LEFT_CENTER,
            quiet,
            text::row(),
            colour::TEXT_META,
        );
    }
    if !count.is_empty() {
        words(
            ui,
            room,
            Align2::RIGHT_CENTER,
            count,
            text::row(),
            colour::TEXT_META,
        );
    }
    Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max)
}

/// A list's [`column_head`] with a + before its count, to add one: the
/// room under it, and whether the + was clicked. `add` names the button.
pub(crate) fn column_head_add(
    ui: &mut Ui,
    rect: Rect,
    title: &str,
    count: &str,
    add: &str,
) -> (Rect, bool) {
    let (under, plus) = column_head_plus(ui, rect, title, count, add);
    (under, plus.clicked())
}

/// [`column_head_add`] giving the +'s response, for a menu to hang on it.
pub(crate) fn column_head_plus(
    ui: &mut Ui,
    rect: Rect,
    title: &str,
    count: &str,
    add: &str,
) -> (Rect, Response) {
    let under = column_head(ui, rect, title, "", count);
    let room = Rect::from_min_max(rect.min, pos2(rect.right(), under.top()))
        .shrink2(vec2(size::ROW_PAD, 0.0));
    let count_w = if count.is_empty() {
        0.0
    } else {
        width_of(ui, count, text::row()) + size::GAP
    };
    let spot = Rect::from_center_size(
        pos2(
            room.right() - count_w - size::ICON_BUTTON / 2.0,
            room.center().y,
        ),
        vec2(size::ICON_BUTTON, size::ICON_BUTTON),
    );
    let mut button = ui.new_child(egui::UiBuilder::new().max_rect(spot));
    let plus = super::fields::icon_button(&mut button, Icon::Plus, add).on_hover_text(add);
    (under, plus)
}

/// Quiet words that wrap, set in from `rect`'s corner: what an empty
/// panel says.
pub(crate) fn empty_note(ui: &mut Ui, rect: Rect, note: &str) {
    let room = rect.shrink2(vec2(size::ROW_PAD, size::ROW_PAD));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room));
    super::widgets::sentence(&mut child, note);
}

/// A document tab in a centre's strip, as Solis's: its icon and name, lit
/// with the accent along its top while `front`, and a × at its right end
/// that closes it, as a middle click on it does. The tab's response, and
/// whether it was closed.
pub(crate) fn closable_doc_tab(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    front: bool,
) -> (Response, bool) {
    let close_room = size::GAP + size::ICON_SMALL;
    let width = size::DOC_TAB_PAD * 2.0
        + size::ICON_SMALL
        + size::GAP
        + width_of(ui, name, text::tab())
        + close_room;
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, size::DOC_TAB_H), Sense::click_and_drag());
    let close_spot = Rect::from_center_size(
        pos2(
            rect.right() - size::DOC_TAB_PAD - size::ICON_SMALL / 2.0,
            rect.center().y,
        ),
        vec2(size::ICON_SMALL, size::ICON_SMALL),
    );
    let close = {
        let close = ui.interact(
            close_spot.expand(2.0),
            response.id.with("close"),
            Sense::click(),
        );
        close
            .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Close {name}")));
        #[cfg(test)]
        super::test_window::note(&close, &format!("Close {name}"));
        close
    };
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, front, name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (fill, ink) = if front {
            (colour::VIEWPORT, colour::TEXT_EMPHASIS)
        } else if response.hovered() {
            (colour::HOVER, colour::TEXT_PRIMARY)
        } else {
            (colour::SHELF_BAR, colour::TEXT_META)
        };
        painter.rect_filled(rect, 0.0, fill);
        if front {
            painter.hline(
                rect.x_range(),
                rect.top() + 0.5,
                Stroke::new(size::LINE, colour::ACCENT),
            );
        }
        let spot = Rect::from_center_size(
            pos2(
                rect.left() + size::DOC_TAB_PAD + size::ICON_SMALL / 2.0,
                rect.center().y,
            ),
            vec2(size::ICON_SMALL, size::ICON_SMALL),
        );
        icons::icon(painter, spot, icon, ink);
        let room = Rect::from_min_max(pos2(spot.right() + size::GAP, rect.top()), rect.max);
        let font = if front {
            text::tab_active()
        } else {
            text::tab()
        };
        words(ui, room, Align2::LEFT_CENTER, name, font, ink);
        let ink = if close.hovered() {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_META
        };
        icons::icon(ui.painter(), close_spot, Icon::Close, ink);
    }
    // The ×, or a middle click anywhere on the tab, closes it.
    let closed =
        close.on_hover_text(format!("Close {name}")).clicked() || response.middle_clicked();
    (response, closed)
}

/// The + after the last document tab, as Solis's: a square as tall as the
/// tabs, its plus quiet until the pointer is on it. `hint` says what it
/// opens.
pub(crate) fn new_tab_button(ui: &mut Ui, hint: &str) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(size::DOC_TAB_H, size::DOC_TAB_H), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, hint));
    #[cfg(test)]
    super::test_window::note(&response, hint);
    if ui.is_rect_visible(rect) {
        let ink = if response.hovered() {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_META
        };
        let spot = Rect::from_center_size(rect.center(), vec2(size::ICON_SMALL, size::ICON_SMALL));
        icons::icon(ui.painter(), spot, Icon::Plus, ink);
    }
    response.on_hover_text(hint)
}

/// A row of a list down a column (a page's clips, bones, screen parts,
/// conversations, speakers, effects): lit while `picked`, lighter under
/// the pointer, with its `icon` in its colour if it has one, its `name`
/// `depth` steps in, and a `quiet` word at the right. An empty `name`
/// leaves room for a field drawn over it (renaming). The row and its
/// response.
pub(crate) fn list_row(
    ui: &mut Ui,
    icon: Option<(Icon, egui::Color32)>,
    name: &str,
    quiet: &str,
    depth: usize,
    picked: bool,
) -> (Rect, Response) {
    list_row_sensing(ui, icon, name, quiet, depth, picked, Sense::click())
}

/// A [`list_row`] that also senses what `sense` asks, such as a drag.
pub(crate) fn list_row_sensing(
    ui: &mut Ui,
    icon: Option<(Icon, egui::Color32)>,
    name: &str,
    quiet: &str,
    depth: usize,
    picked: bool,
    sense: Sense,
) -> (Rect, Response) {
    let (row, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), size::TREE_ROW_H), sense);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, picked, name));
    #[cfg(test)]
    super::test_window::note(&response, name);
    if !ui.is_rect_visible(row) {
        return (row, response);
    }
    let painter = ui.painter();
    let round = CornerRadius::same(size::radius::SMALL);
    if picked {
        painter.rect_filled(row, round, colour::SELECT_ROW);
    } else if response.hovered() {
        painter.rect_filled(row, round, colour::ROW_HOVER);
    }
    let mut left = row.left() + size::ROW_PAD + depth as f32 * size::TREE_LEVEL;
    if let Some((icon, ink)) = icon {
        let spot = Rect::from_center_size(
            pos2(left + size::ICON_SMALL / 2.0, row.center().y),
            vec2(size::ICON_SMALL, size::ICON_SMALL),
        );
        icons::icon(painter, spot, icon, ink);
        left = spot.right() + size::GAP;
    }
    let room = Rect::from_min_max(
        pos2(left, row.top()),
        pos2(row.right() - size::ROW_PAD, row.bottom()),
    );
    let mut left = room;
    if !quiet.is_empty() {
        words(
            ui,
            room,
            Align2::RIGHT_CENTER,
            quiet,
            text::small(),
            colour::TEXT_META,
        );
        let wide = super::widgets::width_of(ui, quiet, text::small());
        left.set_right(room.right() - wide - size::GAP);
    }
    if !name.is_empty() {
        let (font, ink) = (text::row(), colour::TEXT_PRIMARY);
        super::widgets::words_cut(ui, left, Align2::LEFT_CENTER, name, font, ink);
    }
    (row, response)
}

/// A row of a tree, as the Level list's entities and categories and the
/// Library's folders are: what it shows.
pub(crate) struct TreeRow<'a> {
    /// Its name; empty while a rename field is drawn over it.
    pub(crate) name: &'a str,
    pub(crate) icon: Icon,
    /// How many steps in.
    pub(crate) depth: usize,
    /// Room for a fold arrow before its icon (every row in a tree that has
    /// arrows, so their icons line up), and the arrow itself while it has
    /// something to fold: down when open.
    pub(crate) fold_room: bool,
    pub(crate) folded: Option<bool>,
    /// What tells its fold arrow from others'.
    pub(crate) fold_id: Id,
    pub(crate) picked: bool,
    /// Greyed: there but not its own (a copy's children from its file).
    pub(crate) quiet: bool,
    /// A family's band under it, if it's in one.
    pub(crate) band: Option<egui::Color32>,
    /// A strong line over it, starting a new group.
    pub(crate) line_above: bool,
    /// Outlined: something being dragged is over it, to drop into it.
    pub(crate) drop_here: bool,
    /// Marks at its end, right to left (a copy's link, a warning).
    pub(crate) marks: &'a [(Icon, egui::Color32)],
    /// A count, or quiet words, at its right, cut to fit; and their colour.
    pub(crate) count: &'a str,
    pub(crate) count_ink: egui::Color32,
    /// Whether it can be dragged as well as clicked.
    pub(crate) draggable: bool,
}

/// What a [`tree_row`] gives back: its response, whether its fold arrow
/// was clicked, and the box its name sits in (for a rename field).
pub(crate) struct TreeAnswer {
    pub(crate) response: Response,
    pub(crate) fold_clicked: bool,
    pub(crate) words: Rect,
    /// Where each of its marks is drawn, in the order given.
    pub(crate) marks_at: Vec<Rect>,
}

/// A row of a tree, one look for every tree in the editor: lit while
/// picked, lighter under the pointer (or outlined while something is
/// dragged over it), its fold arrow, its icon `depth` steps in, its name
/// cut to fit, and its marks and count at the right.
pub(crate) fn tree_row(ui: &mut Ui, row: &TreeRow<'_>) -> TreeAnswer {
    let sense = if row.draggable {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), size::TREE_ROW_H), sense);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, row.picked, row.name));
    #[cfg(test)]
    super::test_window::note(&response, row.name);
    let painter = ui.painter();
    if let Some(band) = row.band {
        painter.rect_filled(rect, 0.0, band);
    }
    if row.line_above {
        painter.hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(size::LINE, colour::STRONG_LINE),
        );
    }
    if row.picked {
        painter.rect_filled(rect, 0.0, colour::SELECT_ROW);
    } else if row.drop_here {
        painter.rect_stroke(
            rect.shrink(1.0),
            3.0,
            Stroke::new(1.0, colour::ACCENT),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        painter.rect_filled(rect, 0.0, colour::ROW_HOVER);
    }
    let fold_w = if row.fold_room {
        size::TREE_FOLD_W
    } else {
        0.0
    };
    let left = rect.left() + size::ROW_PAD + fold_w + row.depth as f32 * size::TREE_LEVEL;
    let mut fold_clicked = false;
    if let Some(folded) = row.folded {
        let fold = Rect::from_min_size(
            pos2(left - size::TREE_FOLD_W - 2.0, rect.top()),
            vec2(size::TREE_FOLD_W, rect.height()),
        );
        let arrow = if folded {
            Icon::ChevronRight
        } else {
            Icon::ChevronDown
        };
        let spot = Rect::from_center_size(fold.center(), vec2(size::FOLD_ICON, size::FOLD_ICON));
        icons::icon(painter, spot, arrow, colour::TEXT_META);
        fold_clicked = ui.interact(fold, row.fold_id, Sense::click()).clicked();
    }
    let ink = if row.picked {
        colour::TEXT_EMPHASIS
    } else if row.quiet {
        colour::TEXT_META
    } else {
        colour::TEXT_BODY
    };
    let spot = Rect::from_center_size(
        pos2(left + size::ROW_ICON / 2.0, rect.center().y),
        vec2(size::ROW_ICON, size::ROW_ICON),
    );
    icons::icon(
        ui.painter(),
        spot,
        row.icon,
        if row.picked {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_META
        },
    );
    // Marks at the end, right to left.
    let mut right = rect.right() - size::ROW_PAD;
    let mut marks_at = Vec::with_capacity(row.marks.len());
    for (icon, mark_ink) in row.marks {
        let mark = Rect::from_center_size(
            pos2(right - size::ROW_ICON / 2.0, rect.center().y),
            vec2(size::ROW_ICON, size::ROW_ICON),
        );
        icons::icon(ui.painter(), mark, *icon, *mark_ink);
        marks_at.push(mark);
        right = mark.left() - size::GAP;
    }
    if !row.count.is_empty() {
        // The name comes first: it keeps the room it needs, to half the row.
        let whole = right - spot.right() - size::GAP;
        let name_w = width_of(ui, row.name, text::row()).min(whole / 2.0);
        let count_w = width_of(ui, row.count, text::row()).min(whole - name_w - size::GAP);
        let count_room = Rect::from_min_max(
            pos2(right - count_w, rect.top()),
            pos2(right, rect.bottom()),
        );
        super::widgets::words_cut(
            ui,
            count_room,
            Align2::RIGHT_CENTER,
            row.count,
            text::row(),
            row.count_ink,
        );
        right -= count_w + size::GAP;
    }
    let room = Rect::from_min_max(
        pos2(spot.right() + size::GAP, rect.top()),
        pos2(right.max(spot.right() + size::GAP), rect.bottom()),
    );
    if !row.name.is_empty() {
        super::widgets::words_cut(ui, room, Align2::LEFT_CENTER, row.name, text::row(), ink);
    }
    TreeAnswer {
        response,
        fold_clicked,
        words: room,
        marks_at,
    }
}

/// A folder's row in a tree, as the Library's folders and the Level list's
/// categories are: a fold arrow while `folded` is given (down when open),
/// a folder icon `depth` steps in, its name, and `count` at the right; lit
/// while `front`. The row's response, and whether its arrow was clicked.
pub(crate) fn folder_row(
    ui: &mut Ui,
    name: &str,
    depth: usize,
    front: bool,
    folded: Option<bool>,
    count: &str,
) -> (Response, bool) {
    let fold_id = ui.id().with(("fold", name));
    let answer = tree_row(
        ui,
        &TreeRow {
            name,
            icon: Icon::Library,
            depth,
            fold_room: folded.is_some(),
            folded,
            fold_id,
            picked: front,
            quiet: false,
            band: None,
            line_above: false,
            drop_here: false,
            marks: &[],
            count,
            count_ink: colour::TEXT_META,
            draggable: false,
        },
    );
    (answer.response, answer.fold_clicked)
}

/// A tab on the bottom panel's bar: its icon, its name and a count after
/// it if any, on a lighter fill while `front`.
pub(crate) fn bottom_tab(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    count: &str,
    front: bool,
) -> Response {
    counted_tab(ui, icon, name, count, colour::TEXT_META, front)
}

/// As [`bottom_tab`], its count in `count_ink`: the Links tab's count of
/// broken links is in the error's red.
pub(crate) fn counted_tab(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    count: &str,
    count_ink: egui::Color32,
    front: bool,
) -> Response {
    let font = if front {
        text::tab_active()
    } else {
        text::tab()
    };
    let count_w = if count.is_empty() {
        0.0
    } else {
        size::GAP + width_of(ui, count, text::tab())
    };
    let width = 2.0 * size::BOTTOM_TAB_PAD
        + size::ICON_SMALL
        + size::GAP
        + width_of(ui, name, font.clone())
        + count_w;
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::BOTTOM_TAB_H), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, front, name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let radius = CornerRadius::same(size::radius::TAB);
        let ink = if front {
            painter.rect_filled(rect, radius, colour::LINE);
            colour::TEXT_EMPHASIS
        } else if response.hovered() {
            painter.rect_filled(rect, radius, colour::HOVER);
            colour::TEXT_PRIMARY
        } else {
            colour::TEXT_LABEL
        };
        let spot = Rect::from_center_size(
            pos2(
                rect.left() + size::BOTTOM_TAB_PAD + size::ICON_SMALL / 2.0,
                rect.center().y,
            ),
            vec2(size::ICON_SMALL, size::ICON_SMALL),
        );
        icons::icon(painter, spot, icon, ink);
        let room = Rect::from_min_max(pos2(spot.right() + size::GAP, rect.top()), rect.max);
        words(ui, room, Align2::LEFT_CENTER, name, font.clone(), ink);
        if !count.is_empty() {
            let room = rect.shrink2(vec2(size::BOTTOM_TAB_PAD, 0.0));
            words(
                ui,
                room,
                Align2::RIGHT_CENTER,
                count,
                text::tab(),
                count_ink,
            );
        }
    }
    response
}

/// The status bar's dot: a small round mark in `ink`, always beside
/// words. Where the words after it start.
pub(crate) fn status_dot(ui: &Ui, left: f32, middle_y: f32, ink: egui::Color32) -> f32 {
    let r = size::STATUS_DOT / 2.0;
    ui.painter().circle_filled(pos2(left + r, middle_y), r, ink);
    left + size::STATUS_DOT + size::GAP
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;

/// A row of the bottom panel's lists (Problems, Changes), `height` high:
/// lit while `picked`, lighter under the pointer, its `icon` in its colour
/// if it has one, its `words`, and `after` greyed behind them. The row and
/// its response; what else it holds (buttons) goes at its right.
pub(crate) fn message_row(
    ui: &mut Ui,
    height: f32,
    icon: Option<(Icon, egui::Color32)>,
    said: &str,
    after: &str,
    picked: bool,
) -> (Rect, Response) {
    let (row, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, picked, said));
    if !ui.is_rect_visible(row) {
        return (row, response);
    }
    let painter = ui.painter();
    if picked {
        painter.rect_filled(row, 0.0, colour::SELECT_ROW);
    } else if response.hovered() {
        painter.rect_filled(row, 0.0, colour::ROW_HOVER);
    }
    let mut left = row.left() + size::PROBLEM_ROW_PAD;
    if let Some((icon, ink)) = icon {
        let spot = Rect::from_center_size(
            pos2(left + size::PROBLEM_ICON / 2.0, row.center().y),
            vec2(size::PROBLEM_ICON, size::PROBLEM_ICON),
        );
        icons::icon(painter, spot, icon, ink);
        left = spot.right() + size::GAP + 2.0;
    }
    let words_at = Rect::from_min_max(pos2(left, row.top()), row.max);
    words(
        ui,
        words_at,
        Align2::LEFT_CENTER,
        said,
        text::row(),
        colour::TEXT_BODY,
    );
    if !after.is_empty() {
        let shift = width_of(ui, said, text::row()) + size::GAP * 2.0;
        let after_at = Rect::from_min_max(pos2(left + shift, row.top()), row.max);
        words(
            ui,
            after_at,
            Align2::LEFT_CENTER,
            after,
            text::row(),
            colour::TEXT_META,
        );
    }
    (row, response)
}

/// A row like [`message_row`] whose words wrap onto more lines when the
/// row is too narrow for them, so nothing (a fix at a message's end) runs
/// off its edge: at least `least` high, taller for each line more. Its
/// `after` follows `said` on the same lines. The row and its response.
pub(crate) fn wrapped_message_row(
    ui: &mut Ui,
    least: f32,
    icon: Option<(Icon, egui::Color32)>,
    said: &str,
    after: &str,
) -> (Rect, Response) {
    let width = ui.available_width();
    let left = size::PROBLEM_ROW_PAD
        + if icon.is_some() {
            size::PROBLEM_ICON + size::GAP + 2.0
        } else {
            0.0
        };
    let galley = message_galley(
        ui,
        said,
        after,
        (width - left - size::PROBLEM_ROW_PAD).max(1.0),
    );
    let one_line = text::row().size * 1.4;
    let height = least.max(least + galley.size().y - one_line);
    let (row, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, false, said));
    if !ui.is_rect_visible(row) {
        return (row, response);
    }
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(row, 0.0, colour::ROW_HOVER);
    }
    // The first line sits where a one-line row's would.
    let top = row.top() + (least - galley.rows.first().map_or(one_line, |r| r.height())) / 2.0;
    if let Some((icon, ink)) = icon {
        let spot = Rect::from_center_size(
            pos2(
                row.left() + size::PROBLEM_ROW_PAD + size::PROBLEM_ICON / 2.0,
                row.top() + least / 2.0,
            ),
            vec2(size::PROBLEM_ICON, size::PROBLEM_ICON),
        );
        icons::icon(painter, spot, icon, ink);
    }
    painter.galley(pos2(row.left() + left, top), galley, colour::TEXT_BODY);
    (row, response)
}

/// `said` in the body's ink and `after` greyed behind it, wrapped at
/// `width`.
fn message_galley(ui: &Ui, said: &str, after: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    use egui::text::{LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    job.append(
        said,
        0.0,
        TextFormat::simple(text::row(), colour::TEXT_BODY),
    );
    if !after.is_empty() {
        job.append(
            after,
            size::GAP * 2.0,
            TextFormat::simple(text::row(), colour::TEXT_META),
        );
    }
    job.wrap.max_width = width;
    ui.painter().layout_job(job)
}

/// A row of a settings table (the Input page's actions, the tags), `height`
/// high, its columns drawn by the page over it: a line over it, lit with
/// the accent's bar at its left while `picked`, lighter under the pointer.
/// `name` is what it's for. The row and its response.
pub(crate) fn table_row(ui: &mut Ui, height: f32, name: &str, picked: bool) -> (Rect, Response) {
    let (row, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, picked, name));
    let painter = ui.painter();
    painter.hline(
        row.x_range(),
        row.top(),
        Stroke::new(size::LINE, colour::LINE),
    );
    if picked {
        painter.rect_filled(row, 0.0, colour::SELECT_ROW);
        let bar = Rect::from_min_size(row.min, vec2(size::TAB_UNDERLINE, row.height()));
        painter.rect_filled(bar, 0.0, colour::ACCENT);
    } else if response.hovered() {
        painter.rect_filled(row, 0.0, colour::ROW_HOVER);
    }
    (row, response)
}
