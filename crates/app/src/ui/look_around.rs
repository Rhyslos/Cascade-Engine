//! One way of looking around a drawing, shared by every view that draws
//! something fitted into its area (a skeleton, a screen, a clip's frames,
//! an effect, a picture being cut): a `Look` laid over that fit, steered
//! the same way everywhere, as the level view and the graph are. The
//! middle button drags the view (and the right, where the view has no
//! other use for it), the wheel zooms towards the pointer, and `F` fits
//! the drawing again.
//!
//! A point the view would draw at `base` (fitted) is drawn at
//! `area.center() + pan + (base - area.center()) * zoom`.

use eframe::egui::{self, Pos2, Rect, Response, Ui, Vec2};

/// The least and most a look zooms, over the fitted drawing.
pub(crate) const ZOOM: (f32, f32) = (0.1, 16.0);

/// How a view looks at its drawing, over the drawing as fitted: moved by
/// `pan` screen points, and `zoom` times as big.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    pub(crate) pan: Vec2,
    pub(crate) zoom: f32,
}

impl Default for Look {
    /// The drawing as fitted.
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

impl Look {
    /// Where `base`, a point of the fitted drawing in `area`, is drawn.
    pub(crate) fn place(&self, area: Rect, base: Pos2) -> Pos2 {
        area.center() + self.pan + (base - area.center()) * self.zoom
    }

    /// The point of the fitted drawing in `area` drawn at `at`.
    pub(crate) fn unplace(&self, area: Rect, at: Pos2) -> Pos2 {
        area.center() + (at - area.center() - self.pan) / self.zoom.max(f32::EPSILON)
    }

    /// Where `base`, a box of the fitted drawing in `area`, is drawn.
    pub(crate) fn rect(&self, area: Rect, base: Rect) -> Rect {
        Rect::from_min_max(self.place(area, base.min), self.place(area, base.max))
    }

    /// Zooms by `by` times, keeping the drawing under `at` where it is.
    pub(crate) fn zoom_at(&mut self, area: Rect, at: Pos2, by: f32) {
        let zoom = (self.zoom * by).clamp(ZOOM.0, ZOOM.1);
        let towards = at - area.center();
        self.pan = towards - (towards - self.pan) * (zoom / self.zoom.max(f32::EPSILON));
        self.zoom = zoom;
    }

    /// Steers it from the view's `response` over `area`: a drag with the
    /// middle button (and the right while `right_pans`) moves it, the
    /// wheel zooms towards the pointer, and `F` (with the pointer over it
    /// and no words being typed) fits the drawing again. Whether it
    /// changed.
    pub(crate) fn steer(
        &mut self,
        ui: &Ui,
        response: &Response,
        area: Rect,
        right_pans: bool,
    ) -> bool {
        let before = *self;
        let dragging = response.dragged_by(egui::PointerButton::Middle)
            || (right_pans && response.dragged_by(egui::PointerButton::Secondary));
        if dragging {
            self.pan += response.drag_delta();
        }
        if response.hovered() {
            let (scrolled, fit) =
                ui.input(|i| (i.smooth_scroll_delta.y, i.key_pressed(egui::Key::F)));
            if scrolled != 0.0 {
                let at = response.hover_pos().unwrap_or(area.center());
                self.zoom_at(area, at, (scrolled / 200.0).exp());
            }
            if fit && !ui.ctx().text_edit_focused() {
                *self = Self::default();
            }
        }
        *self != before
    }

    /// Steers it as [`Look::steer`] does, from the pointer over `area`
    /// alone, for a view whose own drawing takes the area's clicks and
    /// drags (a clip's hitboxes): a drag with the middle (or right) button
    /// that began over the area moves it.
    pub(crate) fn steer_over(&mut self, ui: &Ui, area: Rect, right_pans: bool) -> bool {
        let before = *self;
        let (began_here, down, moved, over, scrolled, fit) = ui.input(|i| {
            let began = i.pointer.press_origin().is_some_and(|at| area.contains(at));
            let down = i.pointer.button_down(egui::PointerButton::Middle)
                || (right_pans && i.pointer.button_down(egui::PointerButton::Secondary));
            let over = i.pointer.hover_pos().is_some_and(|at| area.contains(at));
            (
                began,
                down,
                i.pointer.delta(),
                over,
                i.smooth_scroll_delta.y,
                i.key_pressed(egui::Key::F),
            )
        });
        if began_here && down {
            self.pan += moved;
        }
        if over {
            if scrolled != 0.0 {
                let at = ui.input(|i| i.pointer.hover_pos()).unwrap_or(area.center());
                self.zoom_at(area, at, (scrolled / 200.0).exp());
            }
            if fit && !ui.ctx().text_edit_focused() {
                *self = Self::default();
            }
        }
        *self != before
    }

    /// Whether it shows the drawing as fitted.
    pub(crate) fn fitted(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether F was pressed this frame over `response`'s view, no words
/// being typed: the drawing asked to be fitted again.
pub(crate) fn fit_asked(ui: &Ui, response: &Response) -> bool {
    response.hovered() && !ui.ctx().text_edit_focused() && ui.input(|i| i.key_pressed(egui::Key::F))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    fn area() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))
    }

    #[test]
    fn as_fitted_nothing_moves() {
        let look = Look::default();
        let at = pos2(37.0, 210.0);
        assert_eq!(look.place(area(), at), at);
        assert_eq!(look.unplace(area(), at), at);
        assert!(look.fitted());
    }

    #[test]
    fn zooming_keeps_the_drawing_under_the_pointer() {
        let mut look = Look {
            pan: vec2(13.0, -8.0),
            zoom: 1.5,
        };
        let pointer = pos2(90.0, 40.0);
        let under = look.unplace(area(), pointer);
        look.zoom_at(area(), pointer, 2.0);
        assert!((look.zoom - 3.0).abs() < 1e-6);
        let now = look.place(area(), under);
        assert!((now - pointer).length() < 1e-3, "{now:?}");
        // Never past its least and most.
        look.zoom_at(area(), pointer, 1000.0);
        assert_eq!(look.zoom, ZOOM.1);
    }

    #[test]
    fn placing_and_unplacing_go_back_and_forth() {
        let look = Look {
            pan: vec2(-50.0, 22.0),
            zoom: 0.4,
        };
        for at in [pos2(0.0, 0.0), pos2(399.0, 1.0), pos2(123.0, 77.0)] {
            let back = look.unplace(area(), look.place(area(), at));
            assert!((back - at).length() < 1e-3);
        }
        let shown = look.rect(
            area(),
            Rect::from_min_size(pos2(100.0, 100.0), vec2(20.0, 10.0)),
        );
        assert!((shown.width() - 8.0).abs() < 1e-4);
    }
}
