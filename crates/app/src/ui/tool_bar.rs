//! A tool bar floating over the view: a row of square buttons, each an
//! icon with its key in a corner, the one in hand lit with the accent.
//! The transform tools sit in one at the view's foot, and the painting
//! tools in another just above it while a tile map is picked.

use super::icons::{self, Icon};
use super::theme::{colour, size, text};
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
        let left = bar.left() + size::TOOL_PAD + n as f32 * (size::TOOL_BUTTON + size::TOOL_GAP);
        let spot = Rect::from_min_size(
            pos2(left, bar.top() + size::TOOL_PAD),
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
