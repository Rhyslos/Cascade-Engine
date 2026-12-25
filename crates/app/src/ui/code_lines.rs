//! The box for game code: its lines numbered, a dot beside each that stops the
//! game, the line it has stopped on lit, and what names are at the ends of
//! lines. A click beside a line's number asks for a stop there.

use super::fields::{named, plain_editing};
use super::theme::{colour, size, text};
use eframe::egui::{
    self, Align2, CornerRadius, Frame, Margin, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    WidgetType, pos2, vec2,
};
use std::collections::BTreeMap;

/// The numbers' width, with room for a dot.
const GUTTER_W: f32 = 52.0;
/// A stop's dot, across.
const DOT: f32 = 9.0;

/// What's shown beside the lines, each counted from 1.
#[derive(Debug, Default)]
pub(crate) struct Marks {
    /// The lines that stop the game, and whether each is on.
    pub(crate) stops: BTreeMap<usize, bool>,
    /// The line it has stopped on.
    pub(crate) here: Option<usize>,
    /// Words after a line's end.
    pub(crate) beside: BTreeMap<usize, String>,
    /// A line to bring into view now.
    pub(crate) show: Option<usize>,
}

/// What happened in the box.
pub(crate) struct Lined {
    /// The code, typed in.
    pub(crate) typed: Response,
    /// The line whose number was clicked.
    pub(crate) clicked: Option<usize>,
}

/// A box for game code, `value`, `height` tall and scrolling, coloured as
/// Ledger colours it (`code_colours.rs`), with `marks` beside its lines.
/// `name` is what it's for.
pub(crate) fn code_lines(
    ui: &mut Ui,
    name: &str,
    value: &mut String,
    height: f32,
    marks: &Marks,
) -> Lined {
    let mut layouter = |ui: &Ui, code: &dyn egui::TextBuffer, width: f32| {
        let job = super::code_colours::job(code.as_str(), colour::TEXT_PRIMARY, width);
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let mut clicked = None;
    let boxed = Frame::new()
        .fill(colour::FIELD)
        .corner_radius(CornerRadius::same(size::radius::CONTROL))
        .inner_margin(Margin::symmetric(0, size::FIELD_PAD as i8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(name)
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    plain_editing(ui);
                    let corner = ui.cursor().min;
                    // Under the words, set once it's known where they are.
                    let lit = ui.painter().add(egui::Shape::Noop);
                    let mut words =
                        ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(
                            corner + vec2(GUTTER_W, 0.0),
                            pos2(ui.max_rect().right() - size::FIELD_PAD, f32::INFINITY),
                        )));
                    let out = egui::TextEdit::multiline(value)
                        .frame(Frame::NONE)
                        .margin(Margin::ZERO)
                        .code_editor()
                        .font(text::mono())
                        .layouter(&mut layouter)
                        .lock_focus(true)
                        .desired_width(f32::INFINITY)
                        .min_size(vec2(0.0, height))
                        .show(&mut words);
                    let full = Rect::from_min_max(
                        corner,
                        pos2(
                            ui.max_rect().right(),
                            out.response.rect.bottom().max(corner.y + height),
                        ),
                    );
                    ui.allocate_rect(full, Sense::hover());
                    let (mut line, mut starts) = (1, true);
                    for (n, row) in out.galley.rows.iter().enumerate() {
                        let shown = row.rect().translate(out.galley_pos.to_vec2());
                        let across = Rect::from_x_y_ranges(full.x_range(), shown.y_range());
                        if starts {
                            if number(ui, name, across, line, marks) {
                                clicked = Some(line);
                            }
                            if marks.here == Some(line) {
                                let fill =
                                    egui::Shape::rect_filled(across, 0.0, colour::CLASH_FILL);
                                ui.painter().set(lit, fill);
                            }
                            if marks.show == Some(line) {
                                ui.scroll_to_rect(across, Some(egui::Align::Center));
                            }
                        }
                        // The words go after the line's last row.
                        let last = row.ends_with_newline || n + 1 == out.galley.rows.len();
                        if last && let Some(words) = marks.beside.get(&line) {
                            ui.painter().text(
                                pos2(shown.right() + size::GAP * 3.0, shown.center().y),
                                Align2::LEFT_CENTER,
                                words,
                                text::small(),
                                colour::WARNING,
                            );
                        }
                        starts = row.ends_with_newline;
                        line += usize::from(starts);
                    }
                    out.response.response
                })
                .inner
        });
    let edge = if boxed.inner.has_focus() {
        colour::ACCENT
    } else {
        colour::FIELD_BORDER
    };
    ui.painter().rect_stroke(
        boxed.response.rect,
        CornerRadius::same(size::radius::CONTROL),
        Stroke::new(size::LINE, edge),
        StrokeKind::Inside,
    );
    named(&boxed.inner, WidgetType::TextEdit, name, value);
    Lined {
        typed: boxed.inner,
        clicked,
    }
}

/// The number of line `line` at the left of its row `across`, with its dot;
/// whether it was clicked.
fn number(ui: &Ui, name: &str, across: Rect, line: usize, marks: &Marks) -> bool {
    let room = Rect::from_min_size(across.min, vec2(GUTTER_W - size::GAP, across.height()));
    if !ui.is_rect_visible(room) {
        return false;
    }
    let response = ui.interact(room, ui.id().with((name, "line", line)), Sense::click());
    #[cfg(test)]
    super::test_window::note(&response, &format!("Line {line}"));
    let stop = marks.stops.get(&line);
    let painter = ui.painter();
    let dot = pos2(room.left() + size::GAP + DOT / 2.0, room.center().y);
    match stop {
        Some(true) => {
            painter.circle_filled(dot, DOT / 2.0, colour::ERROR);
        }
        Some(false) => {
            painter.circle_stroke(dot, DOT / 2.0 - 0.75, Stroke::new(1.5, colour::ERROR));
        }
        None if response.hovered() => {
            painter.circle_filled(dot, DOT / 2.0, colour::ERROR.gamma_multiply(0.35));
        }
        None => {}
    }
    let ink = if marks.here == Some(line) {
        colour::TEXT_PRIMARY
    } else {
        colour::TEXT_META
    };
    painter.text(
        pos2(room.right() - size::GAP, room.center().y),
        Align2::RIGHT_CENTER,
        line.to_string(),
        text::mono(),
        ink,
    );
    let clicked = response.clicked();
    response.on_hover_text(match stop {
        Some(_) => "Click to take the stop away",
        None => "Click to stop the game each time it gets to this line",
    });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::{Window, click};

    #[test]
    fn a_click_beside_a_line_asks_for_a_stop_there_and_the_words_still_take_typing() {
        let mut window = Window::new();
        let mut code = "module Slime {\n    int hp: 3;\n\n}\nend\n".to_string();
        let marks = Marks {
            stops: [(2, true), (4, false)].into(),
            here: Some(2),
            beside: [(2, "hp is 3".to_string())].into(),
            show: None,
        };
        let asked = std::cell::Cell::new(None);
        let mut draw = |ui: &mut Ui| {
            let lined = code_lines(ui, "Code", &mut code, 200.0, &marks);
            if lined.clicked.is_some() {
                asked.set(lined.clicked);
            }
        };
        window.frame(vec![], &mut draw);
        let tops: Vec<f32> = (1..=6)
            .map(|n| window.find(&format!("Line {n}")).center().y)
            .collect();
        assert!(tops.windows(2).all(|w| w[1] > w[0] + 8.0), "{tops:?}");
        let third = window.find("Line 3").center();
        click(&mut window, third, &mut draw);
        assert_eq!(asked.get(), Some(3));
        // A click in the words puts the keyboard there.
        click(&mut window, third + vec2(120.0, 0.0), &mut draw);
        window.frame(vec![egui::Event::Text("x".into())], &mut draw);
        assert_eq!(code.lines().nth(2), Some("x"));
    }
}
