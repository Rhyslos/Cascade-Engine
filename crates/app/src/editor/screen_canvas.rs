//! The Screen page's middle: the game's picture with the screen drawn on
//! it, where parts are picked, moved and resized.

use super::screen_card::{Way, way_of};
use super::screen_draw::{Drawn, Frame, Ground, Pictures, Values, box_of, draw};
use super::screen_elements::{act_on, element_menu};
use super::screen_page::{Focus, OpenScreen};
use super::screen_pen::pen;
use super::screen_pieces::DraggedPiece;
use super::screen_tools::{ScreenTool, holder_at, put_down};
use super::screen_values::say_overlaps;
use crate::ui::theme::{colour, size, text};
use eframe::egui::{self, Rect, Ui, pos2, vec2};
use game::bridge::ScreenState;
use game::screens::{self, Element, Pin, Shows};
use game::shapes::{is_on, outline};
use std::collections::BTreeSet;

/// What the canvas draws a page's screen with.
pub(super) struct Canvas<'a> {
    /// The game's picture, over which the screen is drawn.
    pub(super) frame: Frame,
    /// The window: nothing of the screen is seen past its edges.
    pub(super) glass: Rect,
    /// The room it's all in, the window fitted into it.
    pub(super) room: Rect,
    /// The room's clicks and drags.
    pub(super) response: egui::Response,
    pub(super) pictures: &'a Pictures,
    /// What the screen shows in place of the game's values.
    pub(super) state: &'a ScreenState,
    /// The parts that hides.
    pub(super) gone: BTreeSet<String>,
    pub(super) fonts: &'a super::screen_fonts::ScreenFonts,
    /// Whether what's dragged lands in line with the parts round it.
    pub(super) snap: bool,
    /// The tool in hand, put down once it has drawn something.
    pub(super) tool: &'a mut ScreenTool,
    /// What the picture tool puts down, if one's picked.
    pub(super) picture: Option<&'a DraggedPiece>,
}

/// What's being dragged on the canvas, as it was when it was pressed.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Held {
    /// The handle held, or none for the part itself.
    grab: Option<Grab>,
    offset: [f32; 2],
    size: [f32; 2],
    /// Its box, in the screen's pixels.
    rect: Rect,
    /// The parts that move with it, by name, itself among them unless it's
    /// in one of them, and where each was.
    movers: Vec<(String, [f32; 2])>,
}

/// The screen drawn over the game's picture: a click picks a part, a drag
/// moves it, and the picked one's handles resize it.
pub(super) fn canvas(ui: &mut Ui, page: &mut OpenScreen, on: &mut Canvas<'_>) {
    let response = on.response.clone();
    // Shift picks more, and lets go of one of several.
    let more = ui.input(|i| i.modifiers.shift);
    let ground = on.frame.ground(&page.screen);
    let scale = ground.scale;
    let mut window = ui.new_child(egui::UiBuilder::new().max_rect(on.glass));
    window.set_clip_rect(on.glass.intersect(ui.clip_rect()));
    let boxes = draw(
        &window,
        &on.frame,
        &page.name,
        &page.screen,
        on.pictures,
        &Values {
            texts: Some(&on.state.texts),
            bars: Some(&on.state.bars),
            items: Some(&on.state.items),
            item_words: Some(&on.state.item_words),
            hints: Some(&on.state.hints),
            item_shown: Some(&on.state.item_shown),
            item_colours: Some(&on.state.item_colours),
            gone: Some(&on.gone),
            still: true,
            picked: page.picked,
            fonts: Some(on.fonts),
            ..Values::default()
        },
    );
    #[cfg(test)]
    for drawn in &boxes {
        let name = format!("part {}", page.screen.elements[drawn.element].name);
        crate::ui::test_window::note_at(ui.ctx(), &name, drawn.rect);
    }
    if *on.tool == ScreenTool::Pen {
        pen(ui, page, on, &boxes, &ground);
        return;
    }
    if *on.tool != ScreenTool::Select {
        draw_out(ui, page, on, &boxes, &ground);
        return;
    }
    // The part under the pointer: the last drawn there.
    let hits: Vec<Hit> = boxes
        .iter()
        .map(|d| Hit::of(&page.screen.elements[d.element], d))
        .collect();
    let under = |at: egui::Pos2| {
        hits.iter()
            .rev()
            .find(|d| !d.in_list && d.has(at))
            .or_else(|| hits.iter().rev().find(|d| d.has(at)))
            .map(|d| d.element)
    };
    let own_box = |at: usize| {
        let mut all = boxes.iter().filter(|d| d.element == at);
        let first = all.clone().next()?;
        Some(all.find(|d| d.item.is_none()).unwrap_or(first).rect)
    };
    let all = page.all_picked();
    let several = all.len() > 1;
    let picked_rect = page.picked.and_then(own_box);
    page.picked_size = picked_rect.map(|r| (r.size() / scale).into());
    // The picked part's handles, where it can be resized from.
    let handles: Vec<(Grab, Rect)> = picked_rect
        .filter(|_| !several)
        .filter(|_| {
            page.picked
                .is_some_and(|at| resizable(&page.screen.elements[at]))
        })
        .map(|rect| {
            Grab::ALL
                .iter()
                .map(|g| {
                    let spot = Rect::from_center_size(g.spot(rect), vec2(HANDLE, HANDLE));
                    (*g, spot)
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
    let painter = ui.painter();
    let line = |rect: Rect, ink| {
        let stroke = egui::Stroke::new(size::LINE, ink);
        painter.rect_stroke(rect.expand(1.0), 0.0, stroke, egui::StrokeKind::Outside);
    };
    // The hover light: a softer line round what a click would pick.
    if page.held.is_none()
        && let Some(at) = pointer.filter(|p| on_handle(*p).is_none()).and_then(under)
        && !all.contains(&at)
        && let Some(rect) = own_box(at)
    {
        line(rect, colour::ACCENT.gamma_multiply(0.5));
    }
    for drawn in boxes.iter().filter(|d| all.contains(&d.element)) {
        line(drawn.rect, colour::ACCENT);
    }
    for (_, rect) in &handles {
        painter.rect(
            *rect,
            1.0,
            colour::TEXT_EMPHASIS,
            egui::Stroke::new(size::LINE, colour::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    say_overlaps(ui, on.room, page, &boxes);
    if let (Some(rect), Some(at)) = (picked_rect, page.picked) {
        if several {
            let every = all.iter().filter_map(|at| own_box(*at));
            let whole = every.fold(rect, Rect::union);
            words_pill(ui, on.room, whole, &format!("{} parts", all.len()));
        } else {
            size_pill(ui, on.room, rect, &page.screen.elements[at], scale);
        }
    }
    let held_grab = page.held.as_ref().and_then(|h| h.grab);
    if let Some(grab) = held_grab.or_else(|| pointer.and_then(on_handle)) {
        ui.ctx().set_cursor_icon(grab.cursor());
    }
    // Picked where the press began: a drag has moved on by the time it
    // counts as one. Only the left button picks and moves, as in every
    // view; a press on a handle resizes instead.
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        let grab = on_handle(at);
        // One of several picked takes them all along.
        let on_part = under(at);
        if grab.is_none() {
            match on_part {
                Some(at) if all.contains(&at) => {
                    let others = all.iter().filter(|other| **other != at);
                    let now: Vec<usize> = [at].iter().chain(others).copied().collect();
                    page.pick_all(&now);
                }
                Some(at) if more => page.pick_more(at),
                _ if more => {}
                _ => page.pick(on_part),
            }
        }
        let tops = page.picked_tops();
        let moving = page
            .screen
            .elements
            .iter()
            .filter(|e| tops.contains(&e.name));
        let movers: Vec<_> = moving.map(|e| (e.name.clone(), e.offset)).collect();
        page.held = page.picked.and_then(|picked| {
            let element = &page.screen.elements[picked];
            let rect = own_box(picked)?;
            let corner = ((rect.min - ground.origin) / scale).to_pos2();
            // One fitting what's in it is resized from how big that is.
            let drawn = rect.size() / scale;
            let size = |n: usize| match way_of(element, n) {
                Way::Fit => drawn[n].round(),
                _ => element.size[n],
            };
            Some(Held {
                grab,
                offset: element.offset,
                size: [size(0), size(1)],
                rect: Rect::from_min_size(corner, rect.size() / scale),
                movers,
            })
        });
    }
    if (response.clicked() || response.secondary_clicked())
        && let Some(at) = response.interact_pointer_pos()
    {
        let on_part = under(at);
        let one_of_them = on_part.is_some_and(|at| all.contains(&at));
        match on_part {
            Some(at) if more && response.clicked() => page.pick_more(at),
            _ if more => {}
            // Its menu is for them all.
            _ if response.secondary_clicked() && one_of_them => {}
            _ => page.pick(on_part),
        }
    }
    if response.double_clicked()
        && !more
        && let Some(at) = page.picked
    {
        let words = matches!(
            page.screen.elements[at].shows,
            Shows::Text { .. } | Shows::Button { .. } | Shows::TextBox { .. }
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
    // Measured from the press, while it's held: whole pixels, none lost.
    let moved = ui.input(|i| Some(i.pointer.latest_pos()? - i.pointer.press_origin()?));
    if let (Some(held), Some(moved), Some(at)) = (page.held.clone(), moved, page.picked)
        && at < page.screen.elements.len()
    {
        let mut moved = moved / scale;
        if on.snap {
            let lines = snap_lines(page, at, &held.movers, &boxes, &ground);
            let sides = held.grab.map(Grab::sides);
            let (by, found) = snapped(held.rect, moved, sides, &lines, SNAP_REACH / scale);
            moved = by;
            draw_snap_lines(ui.painter(), &ground, found);
        }
        let flows = flows_in(page, at);
        if held.grab.is_none()
            && !several
            && let Some(way) = flows
            && let Some(pointer) = ui.input(|i| i.pointer.latest_pos())
        {
            let along = (pointer - ground.origin)[way] / scale;
            reorder(page, at, way, along, &boxes, &ground);
        }
        match held.grab {
            Some(grab) => {
                let at = page.picked.unwrap_or(at);
                let element = &mut page.screen.elements[at];
                for (n, side) in grab.sides().into_iter().enumerate() {
                    element.fits[n] &= side == 0;
                }
                (element.offset, element.size) =
                    resized(element.pin, held.offset, held.size, grab, moved);
            }
            None => {
                for (name, from) in &held.movers {
                    let elements = &page.screen.elements;
                    let Some(at) = elements.iter().position(|e| e.name == *name) else {
                        continue;
                    };
                    // Along a row or a column its place is its order there.
                    let flows = flows_in(page, at);
                    let element = &mut page.screen.elements[at];
                    let [across, down] = pin_ways(element.pin);
                    let to = [moved.x * across, moved.y * down];
                    for n in (0..2).filter(|n| flows != Some(*n)) {
                        element.offset[n] = (from[n] + to[n]).round();
                    }
                }
            }
        }
    }
    if !response.dragged() {
        page.held = None;
    } else {
        // Drawn where it now is: this frame drew it before it moved.
        ui.ctx().request_repaint();
    }
}

/// A part as drawn, for what the pointer is on: a shape by its outline, not
/// the box round it.
struct Hit {
    element: usize,
    in_list: bool,
    rect: Rect,
    line: Option<(Vec<[f32; 2]>, bool)>,
}

impl Hit {
    fn of(element: &Element, drawn: &Drawn) -> Self {
        let line = match &element.shows {
            Shows::Shape { points, closed, .. } => {
                Some((outline(points, *closed, box_of(drawn.rect)), *closed))
            }
            _ => None,
        };
        Self {
            element: drawn.element,
            in_list: drawn.item.is_some(),
            rect: drawn.rect,
            line,
        }
    }

    fn has(&self, at: egui::Pos2) -> bool {
        match &self.line {
            Some((line, closed)) => is_on(line, *closed, at.into(), SNAP_REACH),
            None => self.rect.contains(at),
        }
    }
}

/// Draws out a part with the tool in hand: a drag from corner to corner, or
/// a click for one as big as it comes. The tool is put down after.
fn draw_out(ui: &Ui, page: &mut OpenScreen, on: &mut Canvas<'_>, boxes: &[Drawn], ground: &Ground) {
    let response = &on.response;
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    let scale = ground.scale;
    let inside = |at: egui::Pos2| ((at - ground.origin) / scale).to_pos2();
    let laid: Vec<(usize, Rect)> = boxes
        .iter()
        .filter(|d| d.item.is_none())
        .map(|d| {
            (
                d.element,
                Rect::from_min_max(inside(d.rect.min), inside(d.rect.max)),
            )
        })
        .collect();
    let whole = Rect::from_min_size(egui::Pos2::ZERO, ground.size.into());
    let mut done = None;
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        page.drawing = Some(inside(at).round());
    }
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        let at = inside(at).round();
        done = Some([at, at]);
    }
    if let (Some(from), Some(now)) = (page.drawing, ui.ctx().pointer_latest_pos()) {
        let mut moved = inside(now) - from;
        if on.snap {
            let (holder, within) = holder_at(page, &laid, whole, from);
            let mut lines = SnapLines::default();
            lines.add(within);
            for (n, rect) in &laid {
                if page.screen.elements[*n].parent == holder {
                    lines.add(*rect);
                }
            }
            let start = Rect::from_min_size(from, egui::Vec2::ZERO);
            let reach = SNAP_REACH / scale;
            let (by, found) = snapped(start, moved, Some([1, 1]), &lines, reach);
            moved = by;
            draw_snap_lines(ui.painter(), ground, found);
        }
        let to = (from + moved).round();
        let show = |at: egui::Pos2| ground.origin + at.to_vec2() * scale;
        let drawn = Rect::from_two_pos(show(from), show(to));
        let stroke = egui::Stroke::new(size::LINE, colour::ACCENT);
        if *on.tool == ScreenTool::Line {
            ui.painter().line_segment([show(from), show(to)], stroke);
        } else {
            let round = 0.0;
            ui.painter()
                .rect_stroke(drawn, round, stroke, egui::StrokeKind::Outside);
        }
        let size = (to - from).abs();
        words_pill(ui, on.room, drawn, &format!("{} × {}", size.x, size.y));
        ui.ctx().request_repaint();
        if ui.input(|i| i.pointer.any_released()) {
            page.drawing = None;
            done = Some([from, to]);
        }
    }
    if let Some(ends) = done {
        let holder = holder_at(page, &laid, whole, ends[0]);
        put_down(page, *on.tool, ends, holder, on.picture);
        *on.tool = ScreenTool::Select;
    }
}

/// The way the part at `at` follows the others in what it sits in, if they
/// go in a row or a column there.
fn flows_in(page: &OpenScreen, at: usize) -> Option<usize> {
    let elements = &page.screen.elements;
    let parent = elements[at].parent.as_ref()?;
    elements.iter().find(|e| e.name == *parent)?.flows()
}

/// Moves the part at `at` among those it follows, as it's dragged to
/// `along` the way they go: before the first whose middle is past it.
fn reorder(
    page: &mut OpenScreen,
    at: usize,
    way: usize,
    along: f32,
    boxes: &[Drawn],
    ground: &Ground,
) {
    let elements = &mut page.screen.elements;
    let parent = elements[at].parent.clone();
    let after = |d: &&Drawn| {
        let middle = (d.rect.center() - ground.origin)[way] / ground.scale;
        d.element != at && elements[d.element].parent == parent && middle > along
    };
    let next = boxes
        .iter()
        .find(after)
        .map(|d| elements[d.element].name.clone());
    let place = |elements: &[Element]| match &next {
        Some(name) => elements.iter().position(|e| e.name == *name),
        None => elements
            .iter()
            .rposition(|e| e.parent == parent)
            .map(|n| n + 1),
    };
    let now = place(elements).unwrap_or(at);
    if now == at || now == at + 1 {
        return;
    }
    let moving = elements.remove(at);
    let to = place(elements).unwrap_or(elements.len());
    elements.insert(to, moving);
    page.picked = Some(to);
}

/// How big the picked part is and how far from what it's pinned to, on a
/// pill under its box `rect` (over it, where there's no room).
fn size_pill(ui: &Ui, room: Rect, rect: Rect, element: &Element, scale: f32) {
    let [w, h] = [rect.width() / scale, rect.height() / scale].map(|v| v.round());
    let [x, y] = element.offset;
    let away = if x == y {
        format!("{x}")
    } else {
        format!("{x}, {y}")
    };
    let words = format!(
        "{w} × {h} · {away} from the {}",
        element.pin.name().to_lowercase()
    );
    words_pill(ui, room, rect, &words);
}

/// `words` on a pill under `rect`, or over it where there's no room.
fn words_pill(ui: &Ui, room: Rect, rect: Rect, words: &str) {
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(words.to_string(), text::mono(), colour::ON_ACCENT);
    let wide = galley.size() + vec2(2.0 * size::PILL_PAD, 2.0 * size::ROW_GAP);
    let half = wide.x / 2.0;
    let low = room.left() + half;
    let x = rect.center().x.clamp(low, (room.right() - half).max(low));
    let gap = HANDLE + size::GAP;
    let mut pill = Rect::from_min_size(pos2(x - half, rect.bottom() + gap), wide);
    if pill.bottom() > room.bottom() {
        pill = pill.translate(vec2(0.0, rect.top() - gap - pill.bottom()));
    }
    painter.rect_filled(pill, size::radius::CONTROL, colour::ACCENT);
    painter.galley(
        pill.min + vec2(size::PILL_PAD, size::ROW_GAP),
        galley,
        colour::ON_ACCENT,
    );
}

/// How near a line something dragged lands on it, in points.
const SNAP_REACH: f32 = 5.0;

/// The lines a dragged part can land on, across (their x) and down (their
/// y), in the screen's pixels.
#[derive(Debug, Default)]
struct SnapLines([Vec<f32>; 2]);

impl SnapLines {
    /// The edges and middles of `rect`.
    fn add(&mut self, rect: Rect) {
        for n in 0..2 {
            let (low, high) = (rect.min[n], rect.max[n]);
            self.0[n].extend([low, (low + high) / 2.0, high]);
        }
    }
}

/// The edges and middles of what the part at `at` sits in, and of the parts
/// beside it there.
fn snap_lines(
    page: &OpenScreen,
    at: usize,
    movers: &[(String, [f32; 2])],
    boxes: &[Drawn],
    ground: &Ground,
) -> SnapLines {
    let elements = &page.screen.elements;
    let parent = &elements[at].parent;
    let mut lines = SnapLines::default();
    let whole = Rect::from_min_size(egui::Pos2::ZERO, ground.size.into());
    let mut within = Some(whole);
    for drawn in boxes.iter().filter(|d| d.element != at) {
        let element = &elements[drawn.element];
        let holder = Some(&element.name) == parent.as_ref();
        // Those that move with it stay as far away.
        let moves = movers.iter().any(|(name, _)| *name == element.name);
        if holder || (element.parent == *parent && drawn.item.is_none() && !moves) {
            let corner = ((drawn.rect.min - ground.origin) / ground.scale).to_pos2();
            let rect = Rect::from_min_size(corner, drawn.rect.size() / ground.scale);
            if holder {
                within = Some(rect);
            } else {
                lines.add(rect);
            }
        }
    }
    within.into_iter().for_each(|rect| lines.add(rect));
    lines
}

/// `moved` changed so that `rect`, dragged that far (or with only its
/// `sides` dragged, resizing it), lands on the nearest of `lines` within
/// `reach`, each way on its own; and the lines landed on.
fn snapped(
    rect: Rect,
    moved: egui::Vec2,
    sides: Option<[i8; 2]>,
    lines: &SnapLines,
    reach: f32,
) -> (egui::Vec2, [Option<f32>; 2]) {
    let mut by = moved;
    let mut found = [None; 2];
    for way in 0..2 {
        let (low, high) = (rect.min[way], rect.max[way]);
        let own: &[f32] = match sides.map(|s| s[way]) {
            None => &[low, (low + high) / 2.0, high],
            Some(-1) => &[low],
            Some(1) => &[high],
            Some(_) => &[],
        };
        let near = own
            .iter()
            .flat_map(|own| lines.0[way].iter().map(move |line| (line - own, *line)))
            .min_by(|a, b| {
                (a.0 - moved[way])
                    .abs()
                    .total_cmp(&(b.0 - moved[way]).abs())
            });
        if let Some((to, line)) = near.filter(|(to, _)| (to - moved[way]).abs() <= reach) {
            by[way] = to;
            found[way] = Some(line);
        }
    }
    (by, found)
}

/// Draws the lines a drag has landed on, right across the screen.
fn draw_snap_lines(painter: &egui::Painter, ground: &Ground, found: [Option<f32>; 2]) {
    let stroke = egui::Stroke::new(size::LINE, colour::SNAP_LINE);
    let whole = Rect::from_min_size(ground.origin, egui::Vec2::from(ground.size) * ground.scale);
    if let Some(x) = found[0] {
        painter.vline(ground.origin.x + x * ground.scale, whole.y_range(), stroke);
    }
    if let Some(y) = found[1] {
        painter.hline(whole.x_range(), ground.origin.y + y * ground.scale, stroke);
    }
}

/// How big a resize handle is drawn, in points.
pub(super) const HANDLE: f32 = 7.0;

/// A handle of the picked element: a corner or the middle of a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Grab {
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
pub(super) fn resizable(element: &Element) -> bool {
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
pub(super) fn resized(
    pin: Pin,
    offset: [f32; 2],
    size: [f32; 2],
    grab: Grab,
    moved: egui::Vec2,
) -> ([f32; 2], [f32; 2]) {
    let (mut starts, mut ends) = ([0.0; 2], [0.0; 2]);
    for way in 0..2 {
        let by = moved[way].round();
        let side = grab.sides()[way];
        // How far the start (left, top) and end (right, bottom) move,
        // kept from turning the box inside out.
        (starts[way], ends[way]) = match side {
            -1 => (by.min(size[way] - 1.0), 0.0),
            1 => (0.0, by.max(1.0 - size[way])),
            _ => continue,
        };
    }
    ends_moved(pin, offset, size, starts, ends)
}

/// An element's offset and size once its left and top have moved by `start`
/// and its right and bottom by `end`, right and down, whatever it's pinned
/// to.
pub(super) fn ends_moved(
    pin: Pin,
    mut offset: [f32; 2],
    mut size: [f32; 2],
    start: [f32; 2],
    end: [f32; 2],
) -> ([f32; 2], [f32; 2]) {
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
        size[way] += end[way] - start[way];
        offset[way] += match pin_at[way] {
            0 => start[way],
            2 => -end[way],
            _ => (start[way] + end[way]) / 2.0,
        };
    }
    (offset, size)
}

/// Which way an offset goes for a move right and down, at `pin`: from a
/// right or bottom edge, an offset points the other way.
pub(super) fn pin_ways(pin: Pin) -> [f32; 2] {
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

#[cfg(test)]
#[path = "screen_canvas_tests.rs"]
mod tests;
