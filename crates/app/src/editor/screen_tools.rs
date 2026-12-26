//! The Screen page's drawing tools, down the canvas's left: picking,
//! drawing out a panel, an ellipse, a line, a text, a picture or a button,
//! and the pen (`screen_pen.rs`).

use super::screen_canvas::pin_ways;
use super::screen_page::{Focus, OpenScreen};
use super::screen_pieces::DraggedPiece;
use crate::ui::icons::Icon;
use crate::ui::theme::size;
use crate::ui::tool_bar::{ToolButton, tool_column};
use eframe::egui::{self, Key, Rect, pos2, vec2};
use game::screens::{self, Element, Pin, Shows};
use game::shapes::Point;

/// A tool of the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum ScreenTool {
    #[default]
    Select,
    Rectangle,
    Ellipse,
    Line,
    Pen,
    Text,
    Picture,
    Button,
}

/// Every tool, in the order they stand: its icon, name and key.
const TOOLS: [(ScreenTool, Icon, &str, Key); 8] = [
    (ScreenTool::Select, Icon::Select, "Pick and move", Key::Num1),
    (
        ScreenTool::Rectangle,
        Icon::Rectangle,
        "Draw a panel",
        Key::Num2,
    ),
    (
        ScreenTool::Ellipse,
        Icon::Ellipse,
        "Draw an ellipse",
        Key::Num3,
    ),
    (ScreenTool::Line, Icon::Line, "Draw a line", Key::Num4),
    (
        ScreenTool::Pen,
        Icon::Pen,
        "Draw a shape point by point",
        Key::Num5,
    ),
    (ScreenTool::Text, Icon::Words, "Put down words", Key::Num6),
    (
        ScreenTool::Picture,
        Icon::Picture,
        "Put down a picture",
        Key::Num7,
    ),
    (ScreenTool::Button, Icon::Button, "Draw a button", Key::Num8),
];

/// How wide the tools are, with the room round them.
pub(super) const TOOLS_W: f32 =
    size::TOOL_BUTTON + 2.0 * size::TOOL_PAD + 2.0 * size::OVERLAY_INSET;

/// The tool whose key is pressed, if one is.
pub(super) fn tool_key(input: &mut egui::InputState) -> Option<ScreenTool> {
    let none = egui::Modifiers::NONE;
    let pressed = TOOLS.iter().find(|(.., key)| input.consume_key(none, *key));
    pressed.map(|(tool, ..)| *tool)
}

/// The tools, their top left at `at`; a click takes one in hand.
pub(super) fn tools(ui: &mut egui::Ui, at: egui::Pos2, tool: &mut ScreenTool) {
    let buttons = TOOLS.map(|(each, icon, name, key)| ToolButton {
        icon,
        name,
        key: Some(key),
        on: each == *tool,
    });
    if let Some(clicked) = tool_column(ui, at, "screen tools", &buttons) {
        *tool = TOOLS[clicked].0;
    }
}

/// The part `tool` makes, called as is free: drawn out from `from` to `to`
/// in what `within` is (in its pixels), or as big as it comes where those
/// are the same. `picture` is what the picture tool puts down.
fn made(
    page: &OpenScreen,
    tool: ScreenTool,
    from: egui::Pos2,
    to: egui::Pos2,
    picture: Option<&DraggedPiece>,
) -> Option<Element> {
    let name = |base: &str| page.screen.free_name(base);
    let mut element = match tool {
        ScreenTool::Select | ScreenTool::Pen => return None,
        ScreenTool::Rectangle => Element::panel(&name("Panel")),
        ScreenTool::Ellipse => Element::ellipse(&name("Ellipse")),
        ScreenTool::Line => Element::line(&name("Line")),
        ScreenTool::Text => Element::text(&name("Text")),
        ScreenTool::Button => Element::button(&name("Button")),
        ScreenTool::Picture => match picture {
            Some(piece) => piece.part(&page.screen),
            None => Element::picture(&name("Picture")),
        },
    };
    if from == to {
        return Some(element);
    }
    let size = (to - from).abs();
    element.size = [size.x, size.y].map(|v| v.round().max(1.0));
    match &mut element.shows {
        // From where it was begun to where it ended, whichever way.
        Shows::Shape { points, closed, .. } if !*closed => {
            let ends = [from, to].map(|p| {
                let share = |at: f32, a: f32, b: f32| if at > a.min(b) { 1.0 } else { 0.0 };
                Point::sharp([share(p.x, from.x, to.x), share(p.y, from.y, to.y)])
            });
            *points = ends.to_vec();
        }
        // A box drawn out for words breaks them to it.
        Shows::Text { fit, .. } => *fit = screens::Fit::Wrap,
        _ => {}
    }
    Some(element)
}

/// What a part put down at `at` sits in: the last drawn panel or pop-up
/// there, and the box inside it, or the whole screen. `boxes` are the parts
/// as laid out, in the screen's pixels.
pub(super) fn holder_at(
    page: &OpenScreen,
    boxes: &[(usize, Rect)],
    whole: Rect,
    at: egui::Pos2,
) -> (Option<String>, Rect) {
    let on = |(n, rect): &&(usize, Rect)| page.screen.elements[*n].is_box() && rect.contains(at);
    match boxes.iter().rev().find(on) {
        Some((n, rect)) => {
            let holder = &page.screen.elements[*n];
            (Some(holder.name.clone()), rect.shrink(holder.pad))
        }
        None => (None, whole),
    }
}

/// Pins `element` to the corner, edge or middle of `within` its box `rect`
/// is nearest, so it stays there on a window of another shape.
pub(super) fn pin_near(element: &mut Element, rect: Rect, within: Rect) {
    let third = |at: f32, low: f32, long: f32| {
        (((at - low) / long.max(1.0) * 3.0).floor() as i32).clamp(0, 2) as usize
    };
    let middle = rect.center();
    let across = third(middle.x, within.left(), within.width());
    let down = third(middle.y, within.top(), within.height());
    element.pin = Pin::ALL[down * 3 + across];
    let ways = pin_ways(element.pin);
    let ends = [
        [
            rect.left() - within.left(),
            middle.x - within.center().x,
            rect.right() - within.right(),
        ],
        [
            rect.top() - within.top(),
            middle.y - within.center().y,
            rect.bottom() - within.bottom(),
        ],
    ];
    element.offset = [
        (ends[0][across] * ways[0]).round(),
        (ends[1][down] * ways[1]).round(),
    ];
}

/// Puts down what `tool` makes, drawn from `from` to `to` in what holds
/// that place, and picks it; whether there was room for it.
pub(super) fn put_down(
    page: &mut OpenScreen,
    tool: ScreenTool,
    [from, to]: [egui::Pos2; 2],
    (holder, within): (Option<String>, Rect),
    picture: Option<&DraggedPiece>,
) -> bool {
    if page.screen.elements.len() >= screens::MOST_ELEMENTS {
        return false;
    }
    let Some(mut element) = made(page, tool, from, to, picture) else {
        return false;
    };
    let corner = pos2(from.x.min(to.x), from.y.min(to.y));
    let rect = Rect::from_min_size(corner, vec2(element.size[0], element.size[1]));
    if element.shows.is_one_line() {
        // How wide its words are isn't known yet: from where it was put.
        element.offset = (corner - within.min).round().into();
    } else {
        pin_near(&mut element, rect, within);
    }
    element.parent = holder;
    // Words are typed next.
    if matches!(
        element.shows,
        Shows::Text { .. } | Shows::Button { .. } | Shows::TextBox { .. }
    ) {
        page.focus = Some(Focus::Words);
    }
    page.screen.elements.push(element);
    page.picked = Some(page.screen.elements.len() - 1);
    page.typed = None;
    true
}
